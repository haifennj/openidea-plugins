//! Handy Export Jar — OpenIDEA port of the IntelliJ plugin `export-jar`
//! (Handy Export Jar 2).
//!
//! - "Export Jar…" (project view / editor tab / Tools menu): pick the output
//!   jar, choose what to include, compile first (Gradle/Maven), then pack the
//!   selected files and their compiled classes into the jar.
//! - "Export Jar from Local Changes…": the same flow with the files Git would
//!   commit right now (needs the optional `vcs.read` capability).
//!
//! Packing goes through the system `sh` + `zip` (there is no API to write a
//! file outside the project), staging entries under the plugin's private
//! directory first. Compiling runs the project's Gradle/Maven wrapper as a
//! child process and reports progress while it runs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use openidea_plugin::host::{self, Command, Project};
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, FileDialog, FileFilter, Invocation, NotificationLevel, Plugin, register_plugin};
use serde_json::{Value, json};

mod name;
mod plan;
use plan::Fs;

const VIEW: &str = "export";
const MAX_ENTRIES: usize = 10_000;
const FILE_LIMIT: usize = 16 * 1024 * 1024; // read-bytes / write-bytes per file
const MAX_INPUT_FILES: usize = 20_000;

#[derive(Default)]
pub struct ExportJar {
    session: Option<Session>,
}

#[derive(Clone)]
struct Session {
    paths: Vec<String>,
    root: String,
    project_name: String,
    from_changes: bool,
}

impl Plugin for ExportJar {
    fn run_command(&mut self, id: &str, ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        let Some(project) = ctx.project() else {
            return Err("当前窗口没有打开的项目".into());
        };
        match id {
            "export-jar" => {
                let mut paths = ctx.selected_paths();
                if paths.is_empty()
                    && let Some(editor) = ctx.editor()
                {
                    paths.push(editor.path());
                }
                if paths.is_empty() {
                    return Err("请先在项目视图或标签页中选中要导出的文件".into());
                }
                self.start_session(&project, paths, false)?;
            }
            "export-jar-changes" => {
                let draft = host::pending_commit()
                    .map_err(|e| Error::Failed(format!("读取待提交内容失败（需要 vcs.read 权限）：{e}")))?;
                let Some(draft) = draft else {
                    host::notify(NotificationLevel::Warning, "Export Jar", "当前项目不在 Git 仓库中");
                    return Ok(None);
                };
                let paths: Vec<String> =
                    draft.changes.iter().filter(|c| c.status != "deleted").map(|c| c.path.clone()).collect();
                if paths.is_empty() {
                    host::notify(NotificationLevel::Warning, "Export Jar", "当前没有可导出的本地变更（新增/修改）");
                    return Ok(None);
                }
                self.start_session(&project, paths, true)?;
            }
            _ => return Err(Error::NotFound(format!("command {id}"))),
        }
        Ok(None)
    }
}

impl ExportJar {
    fn start_session(&mut self, project: &Project, paths: Vec<String>, from_changes: bool) -> Result<(), Error> {
        let root = project.root()?;
        let project_name = name::project_name(project, &root);
        self.session = Some(Session { paths, root, project_name, from_changes });
        host::reveal_view(VIEW)
    }
}

impl Views for ExportJar {
    fn render(&mut self, view: &str, _viewport: Option<Viewport>, _ctx: &Invocation) -> Result<View, Error> {
        if view != VIEW {
            return Err(Error::NotFound(view.into()));
        }
        // The dialog page draws itself.
        Ok(View::message("Export Jar"))
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if view != VIEW {
            return Err(Error::NotFound(view.into()));
        }
        if event.closed() {
            self.session = None;
            return Ok(());
        }
        let ViewEvent::Message(text) = event else { return Ok(()) };
        let Ok(msg) = serde_json::from_str::<Value>(&text) else { return Ok(()) };
        match msg.get("op").and_then(Value::as_str) {
            Some("init") => self.reply_init(),
            Some("browse") => self.reply_browse(&msg),
            Some("export") => {
                let Some(project) = ctx.project() else {
                    return reply(&done(false, "当前窗口没有打开的项目"));
                };
                self.reply_export(&msg, &project)
            }
            _ => Ok(()),
        }
    }
}

impl ExportJar {
    fn reply_init(&self) -> Result<(), Error> {
        let Some(session) = &self.session else {
            return reply(&json!({ "op": "error", "message": "会话已过期，请重新执行 Export Jar" }));
        };
        let dest = host::storage::get("dest")
            .ok()
            .flatten()
            .filter(|d| !d.trim().is_empty())
            .unwrap_or_else(|| format!("~/Desktop/{}/{}.jar", session.project_name, session.project_name));
        let opt = |key: &str, default: bool| host::storage::get(key).ok().flatten().map(|v| v == "1").unwrap_or(default);
        let files: Vec<Value> = session
            .paths
            .iter()
            .map(|p| json!({ "rel": rel(&session.root, p), "path": p }))
            .collect();
        reply(&json!({
            "op": "init",
            "dest": dest,
            "project": session.project_name,
            "fromChanges": session.from_changes,
            "files": files,
            "opts": {
                "java": opt("opt.java", true),
                "class": opt("opt.class", true),
                "test": opt("opt.test", false),
                "dir": opt("opt.dir", true),
                "compile": opt("opt.compile", true),
            },
        }))
    }

    fn reply_browse(&self, msg: &Value) -> Result<(), Error> {
        let current = msg.get("current").and_then(Value::as_str).unwrap_or("").trim();
        let name = if current.is_empty() { "export.jar".to_string() } else { basename(current).to_string() };
        let picked = host::pick_file(
            "选择导出 Jar",
            &FileDialog {
                save: true,
                name: Some(name),
                filters: vec![FileFilter { name: "Jar 文件".into(), extensions: vec!["jar".into()] }],
            },
        )?;
        match picked {
            Some(path) => reply(&json!({ "op": "browsed", "path": path })),
            None => Ok(()),
        }
    }

    fn reply_export(&mut self, msg: &Value, project: &Project) -> Result<(), Error> {
        let Some(session) = self.session.clone() else {
            return reply(&done(false, "会话已过期，请重新执行 Export Jar"));
        };

        let mut dest = msg.get("dest").and_then(Value::as_str).unwrap_or("").trim().to_string();
        if dest.is_empty() {
            dest = format!("~/Desktop/{}/{}.jar", session.project_name, session.project_name);
        }
        if !(dest.starts_with('/') || dest.starts_with("~/")) {
            return reply(&done(false, "请填写绝对路径（或以 ~/ 开头）"));
        }
        if !dest.to_ascii_lowercase().ends_with(".jar") {
            dest.push_str(".jar");
        }
        let opts = plan::Options {
            java: flag(msg, "java", true),
            class: flag(msg, "class", true),
            test: flag(msg, "test", false),
        };
        let add_dir = flag(msg, "dir", true);
        let compile = flag(msg, "compile", true);

        let task = host::begin_task("Export Jar", true);
        task.report(0, None, Some("准备…"));
        progress("准备…");

        // 1) Expand the selection; its source modules target the compile.
        progress("收集文件…");
        let input = match collect_input_files(project, &session.paths) {
            Ok(files) => files,
            Err(e) => return reply(&done(false, e.to_string())),
        };
        if input.is_empty() {
            return reply(&done(false, "选中的内容里没有可导出的文件"));
        }
        let mut module_roots: Vec<String> = input.iter().filter_map(|f| plan::source_module_root(f)).collect();
        module_roots.sort();
        module_roots.dedup();

        // 2) Compile first, like the original plugin's CompilerManager.make.
        if compile {
            if let Some(tool) = detect_build(project, &session.root) {
                progress("正在编译…");
                match run_build(project, &tool, opts.test, &module_roots) {
                    Ok(outcome) if outcome.ok => {}
                    Ok(outcome) => {
                        return reply(&done(
                            false,
                            format!("编译失败（退出码 {}）：\n{}", outcome.status, outcome.tail),
                        ));
                    }
                    Err(Error::Cancelled) => return reply(&done(false, "已取消")),
                    Err(e) => return reply(&done(false, format!("编译失败：{e}"))),
                }
            } else {
                progress("未检测到 Gradle/Maven，跳过编译");
            }
        }

        // 3) Collect the jar entries.
        let fs = Fs { exists: Box::new(|p: &str| project.exists(p).unwrap_or(false)) };
        let mut entries: BTreeMap<String, String> = BTreeMap::new();
        let mut class_needs: Vec<(String, String, Vec<String>)> = Vec::new(); // (entry dir, stem, dirs)
        let mut skipped = 0u32;
        for (i, file) in input.iter().enumerate() {
            if i % 200 == 0 {
                task.report(i as u32, Some(input.len() as u32), Some("收集文件…"));
            }
            let planned = plan::plan_file(&fs, &session.root, file, opts);
            if let Some((name, src)) = planned.source_entry {
                if plan::valid_entry(&name) {
                    entries.insert(name, src);
                } else {
                    skipped += 1;
                }
            }
            if let Some(stem) = planned.class_stem {
                class_needs.push((planned.class_entry_dir.clone(), stem, planned.class_dirs.clone()));
            }
            if entries.len() > MAX_ENTRIES {
                return reply(&done(false, "条目超过 10000 个，请缩小选择范围"));
            }
        }

        // One directory listing per class directory, then match every stem against it.
        let mut class_dirs: BTreeSet<&str> = BTreeSet::new();
        for (_, _, dirs) in &class_needs {
            for dir in dirs {
                class_dirs.insert(dir.as_str());
            }
        }
        let mut listings: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for dir in &class_dirs {
            listings.insert(dir.to_string(), list_class_files(project, dir));
        }
        for (entry_dir, stem, dirs) in &class_needs {
            for dir in dirs {
                let Some(names) = listings.get(dir) else { continue };
                for name in names {
                    if name.starts_with(stem.as_str()) && name.ends_with(".class") {
                        let entry = if entry_dir.is_empty() { name.clone() } else { format!("{entry_dir}/{name}") };
                        if plan::valid_entry(&entry)
                            && let Some(found) = listings_path(dir, name)
                        {
                            entries.entry(entry).or_insert(found);
                        }
                    }
                }
            }
        }

        if entries.is_empty() {
            return reply(&done(false, "没有可打包的内容（检查勾选选项，或先编译生成 class）"));
        }
        if entries.len() > MAX_ENTRIES {
            return reply(&done(false, "条目超过 10000 个，请缩小选择范围"));
        }

        // 3) Stage the entries under the plugin's private directory.
        progress("写入条目…");
        let plugin_dir = host::fs::plugin_dir()?;
        let stage = format!("{plugin_dir}/jar-{}", now_millis());
        let result = stage_and_zip(project, &stage, &entries, &dest, add_dir, &task);
        // Clean the staging directory whether or not packing worked.
        let _ = run_sh(project, "rm -rf \"$1\"", &[stage.clone()], None);
        match result {
            Ok(written) => {
                host::storage::set("dest", &dest).ok();
                host::storage::set("opt.java", if opts.java { "1" } else { "0" }).ok();
                host::storage::set("opt.class", if opts.class { "1" } else { "0" }).ok();
                host::storage::set("opt.test", if opts.test { "1" } else { "0" }).ok();
                host::storage::set("opt.dir", if add_dir { "1" } else { "0" }).ok();
                host::storage::set("opt.compile", if compile { "1" } else { "0" }).ok();
                let extra = if skipped > 0 { format!("（跳过 {skipped} 个不支持的路径）") } else { String::new() };
                let message = format!("已打包 {written} 个条目 → {dest}{extra}");
                host::notify(NotificationLevel::Info, "Export Jar", &message);
                reply(&done(true, message))
            }
            Err(message) => reply(&done(false, message)),
        }
    }
}

/// Stages every entry and runs `zip`. Returns the number of written entries or
/// an error message for the dialog.
fn stage_and_zip(
    project: &Project,
    stage: &str,
    entries: &BTreeMap<String, String>,
    dest: &str,
    add_dir: bool,
    task: &host::Task,
) -> Result<usize, String> {
    // Create the staging root and every entry directory in one shell call.
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for name in entries.keys() {
        let parts: Vec<&str> = name.split('/').collect();
        let mut prefix = String::new();
        for part in &parts[..parts.len() - 1] {
            prefix.push_str(part);
            prefix.push('/');
            dirs.insert(prefix.clone());
        }
    }
    let dir_list = dirs.iter().cloned().collect::<Vec<_>>().join("\n");
    let mkdir_script = "mkdir -p \"$1\" && cd \"$1\" || exit 1\nwhile IFS= read -r d; do [ -n \"$d\" ] || continue; mkdir -p \"$d\" || exit 1; done";
    let out = run_sh(project, mkdir_script, &[stage.to_string()], Some(&dir_list)).map_err(|e| e.to_string())?;
    if out.status != Some(0) {
        return Err(format!("创建暂存目录失败：{}", last_line(&out.stderr).unwrap_or_default()));
    }

    let total = entries.len();
    let mut written = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for (i, (name, src)) in entries.iter().enumerate() {
        if i % 25 == 0 {
            task.report(i as u32, Some(total as u32), Some("写入条目…"));
            progress(&format!("写入条目 {i}/{total}…"));
        }
        if task.is_cancelled() {
            return Err("已取消".into());
        }
        match project.read_bytes(src) {
            Ok(bytes) if bytes.len() <= FILE_LIMIT => {
                match host::fs::write_bytes(&format!("{stage}/{name}"), &bytes) {
                    Ok(()) => written += 1,
                    Err(e) => failures.push(format!("{name}: {e}")),
                }
            }
            Ok(_) => failures.push(format!("{name}: 文件超过 16 MiB")),
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    }
    if written == 0 {
        return Err(format!(
            "没有写出任何条目{}",
            failures.first().map(|e| format!("：{e}")).unwrap_or_default()
        ));
    }

    // The original jar always carries a Manifest-Version entry.
    if !entries.contains_key("META-INF/MANIFEST.MF")
        && let Err(e) = host::fs::write_file(&format!("{stage}/META-INF/MANIFEST.MF"), "Manifest-Version: 2.5.0\n\n")
    {
        return Err(format!("写入 manifest 失败：{e}"));
    }

    progress("打包 jar…");
    let mut args = vec![stage.to_string(), dest.to_string()];
    if !add_dir {
        args.push("-D".to_string());
    }
    let out = run_sh(project, ZIP_SCRIPT, &args, None).map_err(|e| e.to_string())?;
    if out.status != Some(0) {
        return Err(format!(
            "zip 失败（退出码 {:?}）：{}",
            out.status,
            last_line(&out.stderr).unwrap_or_default()
        ));
    }
    Ok(written)
}

/// `$1` staging directory, `$2` output jar (`~/` expanded), rest: zip flags.
const ZIP_SCRIPT: &str = r#"
cd "$1" || exit 1
out="$2"; shift 2
case "$out" in "~/"*) out="$HOME/${out#\~/}";; esac
mkdir -p "$(dirname "$out")" || exit 1
rm -f "$out" || exit 1
exec zip -r -q -X "$@" "$out" .
"#;

// ------------------------------------------------------------------- compile

enum BuildTool {
    Gradle { dir: String, wrapper: bool },
    Maven { dir: String, wrapper: bool },
}

/// The project's build tool, preferring the usual Gradle wrapper location of
/// this kind of multi-project layout (`aws/modules/gradlew`), then the root.
fn detect_build(project: &Project, root: &str) -> Option<BuildTool> {
    let root = root.trim_end_matches('/');
    let gradle_dirs = [format!("{root}/aws/modules"), root.to_string()];
    for dir in &gradle_dirs {
        if exists(project, &format!("{dir}/gradlew")) {
            return Some(BuildTool::Gradle { dir: dir.clone(), wrapper: true });
        }
    }
    for dir in &gradle_dirs {
        if exists(project, &format!("{dir}/settings.gradle")) || exists(project, &format!("{dir}/settings.gradle.kts")) {
            return Some(BuildTool::Gradle { dir: dir.clone(), wrapper: false });
        }
    }
    if exists(project, &format!("{root}/mvnw")) {
        return Some(BuildTool::Maven { dir: root.to_string(), wrapper: true });
    }
    if exists(project, &format!("{root}/pom.xml")) {
        return Some(BuildTool::Maven { dir: root.to_string(), wrapper: false });
    }
    None
}

/// Gradle tasks for just the selected modules, when `local.gradle` maps them
/// (the Actionsoft layout includes app folders as Gradle projects there).
/// Empty when the mapping cannot be found, so the caller falls back to the
/// whole build.
fn targeted_gradle_tasks(
    project: &Project,
    gradle_dir: &str,
    module_roots: &[String],
    with_tests: bool,
) -> Vec<String> {
    if module_roots.is_empty() {
        return Vec::new();
    }
    let Some(local) = find_local_gradle(project, gradle_dir) else { return Vec::new() };
    let Ok(text) = project.read_file(&local) else { return Vec::new() };
    let mut tasks: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((name, rel)) = parse_local_gradle_line(line) else { continue };
        let suffix = strip_leading_parents(&rel);
        if suffix.is_empty() {
            continue;
        }
        let matched = module_roots.iter().any(|root| {
            let root = root.trim_end_matches('/');
            root == suffix || root.ends_with(&format!("/{suffix}"))
        });
        if matched {
            tasks.push(format!(":{name}:classes"));
            if with_tests {
                tasks.push(format!(":{name}:testClasses"));
            }
        }
    }
    tasks.sort();
    tasks.dedup();
    tasks
}

fn find_local_gradle(project: &Project, gradle_dir: &str) -> Option<String> {
    for candidate in [format!("{gradle_dir}/local.gradle"), "local.gradle".to_string()] {
        if project.exists(&candidate).unwrap_or(false) {
            return Some(candidate);
        }
    }
    project.find_files("**/local.gradle", 5).ok()?.first().cloned()
}

/// `project(':com.demo').projectDir = new File(settingsDir,'../../apps/x')`
/// → (`com.demo`, `../../apps/x`).
fn parse_local_gradle_line(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("project(':")?;
    let (name, rest) = rest.split_once("')")?;
    if !rest.contains("projectDir") {
        return None;
    }
    let (_, tail) = rest.split_once("settingsDir,'")?;
    let (rel, _) = tail.split_once("')")?;
    Some((name.to_string(), rel.to_string()))
}

/// Drops the leading `../` segments of a local.gradle path, leaving a suffix
/// that can be matched against an absolute module path.
fn strip_leading_parents(rel: &str) -> String {
    let mut parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    while parts.first() == Some(&"..") {
        parts.remove(0);
    }
    parts.join("/")
}

struct BuildOutcome {
    ok: bool,
    status: i32,
    tail: String,
}

fn run_build(project: &Project, tool: &BuildTool, with_tests: bool, module_roots: &[String]) -> Result<BuildOutcome, Error> {
    let (dir, line) = match tool {
        BuildTool::Gradle { dir, wrapper } => {
            let gradle = if *wrapper { "./gradlew" } else { "gradle" };
            // Compile only the selected modules when local.gradle maps them.
            let mut tasks = targeted_gradle_tasks(project, dir, module_roots, with_tests);
            if tasks.is_empty() {
                tasks.push("classes".into());
                if with_tests {
                    tasks.push("testClasses".into());
                }
            }
            (dir.clone(), format!("{gradle} --console=plain -q {}", tasks.join(" ")))
        }
        BuildTool::Maven { dir, wrapper } => {
            let mvn = if *wrapper { "./mvnw" } else { "mvn" };
            let tasks = if with_tests { "-q compile test-compile" } else { "-q compile" };
            (dir.clone(), format!("{mvn} {tasks}"))
        }
    };
    let script = format!("cd {} || exit 1; exec {line}", shell_quote(&dir));
    let child = host::start(&Command::new("sh").arg("-c").arg(&script), Some(project))?;
    let task = host::begin_task("Export Jar: 编译", true);
    let started = Instant::now();
    let mut tail: VecDeque<String> = VecDeque::new();
    loop {
        task.report(0, None, Some("编译中…"));
        progress("正在编译…");
        let chunk = child.wait(5_000)?;
        for line in chunk.stdout.lines().chain(chunk.stderr.lines()) {
            let line = line.trim();
            if !line.is_empty() {
                if tail.len() >= 20 {
                    tail.pop_front();
                }
                tail.push_back(line.chars().take(300).collect());
            }
        }
        if let Some(status) = chunk.status {
            return Ok(BuildOutcome {
                ok: status == 0,
                status,
                tail: tail.into_iter().collect::<Vec<_>>().join("\n"),
            });
        }
        if task.is_cancelled() {
            let _ = child.kill();
            return Err(Error::Cancelled);
        }
        if started.elapsed().as_secs() > 15 * 60 {
            let _ = child.kill();
            return Err(Error::Failed("编译超过 15 分钟，已停止（可取消勾选“先编译”）".into()));
        }
    }
}

// ------------------------------------------------------------------- helpers

/// Expands the selection into files: directories are walked, files kept.
fn collect_input_files(project: &Project, paths: &[String]) -> Result<Vec<String>, Error> {
    let mut files: Vec<String> = Vec::new();
    for path in paths {
        let is_dir = project.stat(path).map(|s| s.kind == openidea_plugin::FileKind::Directory).unwrap_or(false);
        if is_dir {
            let out = run_sh(
                project,
                "exec find \"$1\" -type f -not -path '*/.git/*' -not -name .DS_Store -print",
                &[path.clone()],
                None,
            )?;
            for line in out.stdout.lines() {
                let line = line.trim();
                if !line.is_empty() {
                    files.push(line.to_string());
                }
                if files.len() > MAX_INPUT_FILES {
                    return Err(Error::Failed("选中的文件太多（超过 20000 个），请缩小范围".into()));
                }
            }
        } else {
            files.push(path.clone());
        }
    }
    Ok(files)
}

/// The `.class` file names directly inside a class output directory.
fn list_class_files(project: &Project, dir: &str) -> Vec<String> {
    let Ok(out) = run_sh(project, "exec find \"$1\" -maxdepth 1 -type f -name '*.class' -print", &[dir.to_string()], None)
    else {
        return Vec::new();
    };
    out.stdout.lines().map(|l| basename(l.trim()).to_string()).filter(|n| !n.is_empty()).collect()
}

fn listings_path(dir: &str, name: &str) -> Option<String> {
    Some(format!("{dir}/{name}"))
}

fn run_sh(project: &Project, script: &str, args: &[String], stdin: Option<&str>) -> Result<openidea_plugin::ProcessOutput, Error> {
    let mut cmd = Command::new("sh").arg("-c").arg(script).arg("sh");
    for arg in args {
        cmd = cmd.arg(arg);
    }
    host::run_command(&cmd, Some(project), stdin)
}

fn reply(value: &Value) -> Result<(), Error> {
    host::post_view_message(VIEW, &value.to_string())
}

fn done(ok: bool, message: impl Into<String>) -> Value {
    json!({ "op": "done", "ok": ok, "message": message.into() })
}

fn progress(message: &str) {
    let _ = host::post_view_message(VIEW, &json!({ "op": "progress", "message": message }).to_string());
}

fn flag(msg: &Value, key: &str, default: bool) -> bool {
    msg.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn exists(project: &Project, path: &str) -> bool {
    project.exists(path).unwrap_or(false)
}

fn rel(root: &str, path: &str) -> String {
    path.strip_prefix(root.trim_end_matches('/')).unwrap_or(path).trim_start_matches('/').to_string()
}

fn basename(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn last_line(s: &str) -> Option<String> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).last().map(|l| l.chars().take(300).collect())
}

fn now_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

register_plugin!(ExportJar, views);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_reads_bool_or_default() {
        let msg = json!({ "java": false, "test": true });
        assert!(!flag(&msg, "java", true));
        assert!(flag(&msg, "test", false));
        assert!(flag(&msg, "missing", true));
    }

    #[test]
    fn base_and_rel() {
        assert_eq!(basename("/a/b.jar"), "b.jar");
        assert_eq!(rel("/p", "/p/x/y"), "x/y");
    }

    #[test]
    fn parses_local_gradle_project_lines() {
        let line = "project(':com.actionsoft.apps.05abc').projectDir = new File(settingsDir,'../../apps/123/com.actionsoft.apps.05abc')";
        assert_eq!(
            parse_local_gradle_line(line),
            Some(("com.actionsoft.apps.05abc".into(), "../../apps/123/com.actionsoft.apps.05abc".into()))
        );
        assert_eq!(parse_local_gradle_line("include('x')"), None);
        assert_eq!(
            strip_leading_parents("../../apps/123/com.x"),
            "apps/123/com.x"
        );
        let root = "/p/platform/apps/123/com.x";
        assert!(root.ends_with(&format!("/{}", strip_leading_parents("../../apps/123/com.x"))));
    }

    #[test]
    fn done_payload_shape() {
        let v = done(false, "boom");
        assert_eq!(v["op"], "done");
        assert_eq!(v["ok"], false);
        assert_eq!(v["message"], "boom");
    }
}