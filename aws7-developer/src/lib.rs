//! AWS 7 Developer — OpenIDEA port of the IntelliJ plugin
//! `AWS7DeveloperPlugin` (Actionsoft AWS platform helpers).
//!
//! Commands, all on the project-view context menu:
//! - Write to 'local.gradle' — add (or, when present, remove) the Gradle
//!   include block for the selected app directory, as the original did.
//! - Link App — toggle the symlinks of an app (and its `web/` folder) into the
//!   release directory.
//! - Copy to Desktop — copy the selection to `~/Desktop/<project name>/`.
//! - Run Gradle Task… — ask for a task and run the project's Gradle wrapper in
//!   a terminal tab.
//!
//! Symlinks, deletion, copying and Gradle all go through the system `sh` (the
//! plugin sandbox has no process, delete or symlink API), so the plugin asks
//! for `process:sh`.

use openidea_plugin::host::{self, Command, Project};
use openidea_plugin::{Error, Invocation, NotificationLevel, Plugin, register_plugin};

mod name;
mod release;

#[derive(Default)]
pub struct Aws7Developer;

impl Plugin for Aws7Developer {
    fn run_command(&mut self, id: &str, ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        let Some(project) = ctx.project() else {
            return Err("当前窗口没有打开的项目".into());
        };
        let mut paths = ctx.selected_paths();
        if paths.is_empty()
            && let Some(editor) = ctx.editor()
        {
            // From the editor context menu: act on the file being edited.
            paths.push(editor.path());
        }
        if paths.is_empty() {
            return Err("请在项目视图或编辑器中选中文件或文件夹".into());
        }
        let root = project.root()?;
        match id {
            "write-local-gradle" => write_local_gradle(&project, &root, &paths),
            "link-app" => link_app(&project, &root, &paths),
            "copy-to-desktop" => copy_to_desktop(&project, &root, &paths),
            "run-gradle-task" => run_gradle_task(&project, &root, &paths),
            _ => Err(Error::NotFound(format!("command {id}"))),
        }
    }
}

// ---------------------------------------------------------------- local.gradle

fn write_local_gradle(project: &Project, root: &str, paths: &[String]) -> Result<Option<String>, Error> {
    // `GenerateGradle` also hid `_platform*` directories, unlike Link App.
    let apps: Vec<&String> =
        paths.iter().filter(|p| is_app_dir(project, root, p) && !basename(p).starts_with("_platform")).collect();
    if apps.is_empty() {
        notify(NotificationLevel::Warning, "没有找到有效的应用目录（需包含 manifest.xml 且在 apps/ 下）");
        return Ok(None);
    }
    let Some(local_gradle) = find_local_gradle(project)? else {
        notify(NotificationLevel::Error, "当前项目中没有找到 local.gradle 文件");
        return Ok(None);
    };
    let mut text = project
        .read_file(&local_gradle)
        .map_err(|e| Error::Failed(format!("读取 local.gradle 失败：{e}")))?;
    let mut added = 0;
    let mut removed = 0;
    for app in apps {
        let block = gradle_block(root, app);
        if toggle_block(&mut text, &block) {
            removed += 1;
        } else {
            added += 1;
        }
    }
    project
        .write_file(&local_gradle, &text)
        .map_err(|e| Error::Failed(format!("写入 local.gradle 失败：{e}")))?;
    notify(
        NotificationLevel::Info,
        &format!("已更新 local.gradle：添加 {added} 个，移除 {removed} 个"),
    );
    Ok(None)
}

/// Removes the block when present (the original "Remove from local.gradle"
/// toggle), otherwise appends it. True when it was removed.
fn toggle_block(text: &mut String, block: &str) -> bool {
    if let Some(pos) = text.find(block) {
        text.replace_range(pos..pos + block.len(), "");
        true
    } else {
        text.push_str(block);
        false
    }
}

fn find_local_gradle(project: &Project) -> Result<Option<String>, Error> {
    // Usual locations first (direct checks see git-ignored files too).
    for candidate in
        ["local.gradle", "aws/modules/local.gradle", "modules/local.gradle", "apps/local.gradle", "aws/local.gradle"]
    {
        if project.exists(candidate).unwrap_or(false) {
            return Ok(Some(candidate.to_string()));
        }
    }
    if let Some(first) = project.find_files("**/local.gradle", 10)?.first() {
        return Ok(Some(first.clone()));
    }
    // The project index can miss files (excluded folders, partial index), so
    // fall back to a bounded disk search: shallow, pruned for speed.
    const SCRIPT: &str = "find . -maxdepth 5 \\( -name release -o -name node_modules -o -name .git -o -name target \\) -prune -o -name local.gradle -type f -print 2>/dev/null | head -20";
    let output = host::run_command(&Command::new("sh").arg("-c").arg(SCRIPT), Some(project), None)?;
    Ok(shallowest_path(&output.stdout))
}

/// The shallowest `./…` path printed by the disk search (closest to the root).
fn shallowest_path(stdout: &str) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    for line in stdout.lines() {
        let rel = line.trim().trim_start_matches("./");
        if rel.is_empty() || !rel.ends_with("local.gradle") {
            continue;
        }
        let depth = rel.matches('/').count();
        if best.as_ref().is_none_or(|(d, _)| depth < *d) {
            best = Some((depth, rel.to_string()));
        }
    }
    best.map(|(_, rel)| rel)
}

/// The three lines `GenerateGradle` appended to local.gradle. Paths under
/// `apps/` are written as `../..`-relative, as the original did; other paths
/// are project-relative.
fn gradle_block(root: &str, abs: &str) -> String {
    let app_name = basename(abs);
    let from_root = abs.strip_prefix(root.trim_end_matches('/')).unwrap_or(abs);
    let dir = if abs.contains("/apps/") {
        format!("../..{from_root}")
    } else {
        from_root.trim_start_matches('/').to_string()
    };
    format!(
        "// {app_name}\ninclude('{app_name}')\nproject(':{app_name}').projectDir = new File(settingsDir,'{dir}')\n"
    )
}

// --------------------------------------------------------------------- Link App

/// `$0` sh; triples `link src dst` / `unlink path`. Absolute paths.
const LINK_SCRIPT: &str = r#"
fail=0; done=0
while [ $# -ge 3 ]; do
  op="$1"; a="$2"; b="$3"; shift 3
  case "$op" in
    link) mkdir -p "$(dirname "$b")" && ln -s "$a" "$b" && done=$((done+1)) || { echo "FAIL $a"; fail=1; } ;;
    unlink) rm -rf "$b" && done=$((done+1)) || { echo "FAIL $b"; fail=1; } ;;
  esac
done
echo "DONE $done"
exit $fail
"#;

fn link_app(project: &Project, root: &str, paths: &[String]) -> Result<Option<String>, Error> {
    let apps: Vec<&String> = paths.iter().filter(|p| is_app_dir(project, root, p)).collect();
    if apps.is_empty() {
        notify(NotificationLevel::Warning, "没有找到有效的应用目录（需包含 manifest.xml 且在 apps/ 下）");
        return Ok(None);
    }
    let Some(release) = release::find_release_dir(project, root) else {
        notify(NotificationLevel::Error, "没有找到 AWS release 目录（需包含 bin/conf/application-dev.yml 等标记文件）");
        return Ok(None);
    };
    let mut ops: Vec<(&str, String, String)> = Vec::new();
    let mut has_create = false;
    let mut has_remove = false;
    for app in apps {
        let app_name = basename(app);
        let install_rel = format!("{release}/apps/install/{app_name}");
        let web_rel = format!("{release}/webserver/webapps/portal/apps/{app_name}");
        if exists(project, &install_rel) {
            ops.push(("unlink", String::new(), abs_path(root, &install_rel)));
            ops.push(("unlink", String::new(), abs_path(root, &web_rel)));
            has_remove = true;
        } else {
            ops.push(("link", app.to_string(), abs_path(root, &install_rel)));
            let web_source = format!("{}/web/{app_name}", app.trim_end_matches('/'));
            if exists(project, &web_source) {
                ops.push(("link", web_source, abs_path(root, &web_rel)));
            }
            has_create = true;
        }
    }

    let mut cmd = Command::new("sh").arg("-c").arg(LINK_SCRIPT).arg("sh");
    for (op, a, b) in &ops {
        cmd = cmd.arg(op).arg(a).arg(b);
    }
    let output = host::run_command(&cmd, Some(project), None)?;
    if let Some(line) = first_fail(&output.stdout, &output.stderr) {
        notify(NotificationLevel::Error, &format!("符号链接操作失败：{line}"));
        return Ok(None);
    }
    let message = match (has_create, has_remove) {
        (true, true) => "符号链接更新成功 - 已删除旧链接并创建新链接",
        (false, true) => "符号链接删除成功",
        _ => "符号链接创建成功",
    };
    notify(NotificationLevel::Info, message);
    Ok(None)
}

// --------------------------------------------------------------- Copy to Desktop

/// `$0` sh; pairs `src dst`. `~/` destinations expand through `$HOME`.
const COPY_SCRIPT: &str = r#"
fail=0; copied=0
while [ $# -ge 2 ]; do
  src="$1"; dst="$2"; shift 2
  case "$dst" in "~/"*) dst="$HOME/${dst#\~/}";; esac
  mkdir -p "$dst" >/dev/null 2>&1 || { echo "FAIL $src"; fail=1; continue; }
  if cp -R "$src" "$dst"/ 2>/dev/null; then copied=$((copied+1)); else echo "FAIL $src"; fail=1; fi
done
echo "COPIED $copied"
exit $fail
"#;

fn copy_to_desktop(project: &Project, root: &str, paths: &[String]) -> Result<Option<String>, Error> {
    let dest = format!("~/Desktop/{}", name::project_name(project, root));
    let mut cmd = Command::new("sh").arg("-c").arg(COPY_SCRIPT).arg("sh");
    for path in paths {
        cmd = cmd.arg(path).arg(&dest);
    }
    let output = host::run_command(&cmd, Some(project), None)?;
    let copied = parse_number(&output.stdout, "COPIED ").unwrap_or(0);
    if let Some(line) = first_fail(&output.stdout, &output.stderr) {
        notify(NotificationLevel::Warning, &format!("复制完成 {copied} 项，失败：{line}"));
    } else {
        notify(NotificationLevel::Info, &format!("已复制 {copied} 项到 {dest}"));
    }
    Ok(None)
}

// -------------------------------------------------------------- Run Gradle Task

fn run_gradle_task(project: &Project, root: &str, paths: &[String]) -> Result<Option<String>, Error> {
    let first = &paths[0];
    let start_dir = if is_dir(project, first) { first.trim_end_matches('/').to_string() } else { parent(first).to_string() };
    let module_dir = find_gradle_module(project, root, &start_dir);
    let Some(task) = host::input("Gradle 任务（多个用空格分隔）", Some("build"))? else {
        return Ok(None);
    };
    let task = task.trim();
    if task.is_empty() {
        return Ok(None);
    }
    if !task.chars().all(|c| c.is_ascii_alphanumeric() || " :-_.".contains(c)) {
        return Err("任务名包含不支持的字符".into());
    }
    let module_rel = {
        let rel = rel(root, &module_dir);
        if rel.is_empty() { ".".to_string() } else { rel }
    };
    let script = format!(
        "cd {} && if [ -x ./gradlew ]; then ./gradlew -p {} {task}; else gradle -p {} {task}; fi",
        shell_quote(root.trim_end_matches('/')),
        shell_quote(&module_rel),
        shell_quote(&module_rel),
    );
    host::open_terminal(&format!("Gradle: {task}"), "sh", &["-c".to_string(), script])?;
    Ok(None)
}

/// The Gradle subproject the original plugin resolved for a directory: the
/// directory itself when it has a build file, else the nearest ancestor, else
/// the first child with one.
fn find_gradle_module(project: &Project, root: &str, dir: &str) -> String {
    let has_build_file = |d: &str| {
        exists(project, &format!("{d}/build.gradle")) || exists(project, &format!("{d}/build.gradle.kts"))
    };
    let root = root.trim_end_matches('/');
    let mut dir = dir.trim_end_matches('/').to_string();
    loop {
        if has_build_file(&dir) || dir == root || dir.is_empty() {
            break;
        }
        dir = parent(&dir).to_string();
    }
    if has_build_file(&dir) {
        return dir;
    }
    let base = rel(root, &dir);
    for pattern in ["{b}/*/build.gradle", "{b}/*/build.gradle.kts"] {
        let glob = pattern.replace("{b}", &base).trim_start_matches('/').to_string();
        if let Ok(files) = project.find_files(&glob, 1)
            && let Some(file) = files.first()
        {
            return parent(file).to_string();
        }
    }
    dir
}

// -------------------------------------------------------------------- helpers

fn notify(level: NotificationLevel, message: &str) {
    host::notify(level, "AWS 7 Developer", message);
}

fn exists(project: &Project, path: &str) -> bool {
    project.exists(path).unwrap_or(false)
}

fn is_dir(project: &Project, path: &str) -> bool {
    project.stat(path).map(|s| s.kind == openidea_plugin::FileKind::Directory).unwrap_or(false)
}

fn basename(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

fn parent(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/",
        Some(i) => &trimmed[..i],
        None => "",
    }
}

fn rel<'a>(root: &str, path: &'a str) -> String {
    path.strip_prefix(root.trim_end_matches('/')).unwrap_or(path).trim_start_matches('/').to_string()
}

fn abs_path(root: &str, rel: &str) -> String {
    format!("{}/{}", root.trim_end_matches('/'), rel.trim_start_matches('/'))
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Whether a selected path is an app directory the original plugin offered its
/// actions for: a directory named after the app (not `_bpm*`), located at
/// `apps/<app>` or directly inside it, with a `manifest.xml`.
fn is_app_dir(project: &Project, root: &str, abs: &str) -> bool {
    if !is_dir(project, abs) {
        return false;
    }
    if basename(abs).starts_with("_bpm") {
        return false;
    }
    let relative = rel(root, abs);
    if relative.contains("apps/install/") || relative.contains("release/") {
        return false;
    }
    let Some(idx) = abs.find("/apps/") else { return false };
    let after = &abs[idx + "/apps/".len()..];
    if after.is_empty() || after.matches('/').count() > 1 {
        return false;
    }
    exists(project, &format!("{abs}/manifest.xml"))
}

fn parse_number(stdout: &str, prefix: &str) -> Option<u32> {
    stdout.lines().find_map(|l| l.trim().strip_prefix(prefix)?.trim().parse().ok())
}

fn first_fail(stdout: &str, stderr: &str) -> Option<String> {
    stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .find(|l| l.starts_with("FAIL "))
        .map(|l| l.trim_start_matches("FAIL ").chars().take(300).collect())
}

register_plugin!(Aws7Developer);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradle_block_for_apps_dir() {
        assert_eq!(
            gradle_block("/Users/me/proj", "/Users/me/proj/apps/com.example.app"),
            "// com.example.app\ninclude('com.example.app')\nproject(':com.example.app').projectDir = new File(settingsDir,'../../apps/com.example.app')\n"
        );
    }

    #[test]
    fn gradle_block_for_other_dir_is_project_relative() {
        assert_eq!(
            gradle_block("/p", "/p/libs/foo"),
            "// foo\ninclude('foo')\nproject(':foo').projectDir = new File(settingsDir,'libs/foo')\n"
        );
    }

    #[test]
    fn gradle_block_toggles_in_and_out() {
        let block = gradle_block("/p", "/p/apps/com.demo");
        let mut text = String::new();
        assert!(!toggle_block(&mut text, &block)); // appended
        assert_eq!(text, block);
        assert!(toggle_block(&mut text, &block)); // removed again
        assert_eq!(text, "");
    }

    #[test]
    fn shallowest_path_picks_closest_to_root() {
        let out = "./aws/modules/local.gradle\n./apps/x/y/local.gradle\n";
        assert_eq!(shallowest_path(out), Some("aws/modules/local.gradle".into()));
        assert_eq!(shallowest_path(""), None);
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn parent_and_basename() {
        assert_eq!(parent("/p/a/b"), "/p/a");
        assert_eq!(parent("/p"), "/");
        assert_eq!(basename("/p/a/b/"), "b");
    }

    #[test]
    fn rel_of_path_inside_root() {
        assert_eq!(rel("/p", "/p/apps/x"), "apps/x");
        assert_eq!(rel("/p", "/p"), "");
    }
}