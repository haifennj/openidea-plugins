//! AWS File Export — OpenIDEA port of the IntelliJ plugin of the same name.
//!
//! Every "一键导出" command packages one fixed group of files/directories from
//! the AWS release directory into a timestamped zip on the Desktop, the same
//! content the original `FileExportAction` copied and zipped.
//!
//! The release directory is located on disk (the IntelliJ plugin used the
//! `release` module instead) and the zip is produced by the system `zip`
//! command run through `sh`, so git-ignored build outputs are included too.

use std::time::{SystemTime, UNIX_EPOCH};

use openidea_plugin::host::{self, Command, Project};
use openidea_plugin::{Error, Invocation, NotificationLevel, Plugin, register_plugin};

mod export_list;
use export_list::{EXPORTS, ExportSpec};
mod name;

#[derive(Default)]
pub struct AwsFileExport;

impl Plugin for AwsFileExport {
    fn run_command(&mut self, id: &str, ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        let Some(project) = ctx.project() else {
            return Err("当前窗口没有打开的项目".into());
        };
        let Some(spec) = EXPORTS.iter().find(|e| e.command_id() == id) else {
            return Err(Error::NotFound(format!("command {id}")));
        };
        run_export(&project, spec)
    }
}

/// `$0` sh, `$1` project root, `$2` zip file name, `$3` project name, `$4…`
/// paths relative to the project root. zip's exit code is passed through
/// (12 = nothing to do).
const SCRIPT: &str = r#"
dest="$HOME/Desktop/$3/$2"
mkdir -p "$(dirname "$dest")" || exit 1
cd "$1" || exit 1
shift 3
zip -r -1 -q -FS "$dest" "$@" -x "*.DS_Store"
exit $?
"#;

fn run_export(project: &Project, spec: &ExportSpec) -> Result<Option<String>, Error> {
    let task = host::begin_task("AWS 一键导出", false);
    task.report(0, None, Some("查找 release 目录…"));

    let root = project.root()?;
    let Some(prefix) = find_release_dir(project, &root)? else {
        host::notify(
            NotificationLevel::Error,
            "AWS File Export",
            "没有在当前项目中找到有效的 AWS release 目录（需要包含 bin/conf/application-dev.yml、bin/conf/server.xml 或 bin/system.xml 等标记文件）。",
        );
        return Ok(None);
    };
    let project_name = name::project_name(project, &root);

    // Keep only paths that exist; the original plugin silently skipped missing ones.
    let mut existing: Vec<String> = Vec::new();
    for path in spec.paths {
        let rel = format!("{prefix}/{path}");
        if project.exists(&rel)? {
            existing.push(rel);
        }
    }
    if existing.is_empty() {
        host::notify(
            NotificationLevel::Warning,
            "AWS File Export",
            &format!("没有找到可导出的文件：{}（release 目录：{prefix}）", spec.name),
        );
        return Ok(None);
    }

    let label = spec.name.replace("一键导出", "");
    let zip_name = format!("{}@{}{}.zip", project_name, utc_timestamp(), label);
    task.report(1, Some(2), Some("正在打包…"));

    let mut cmd = Command::new("sh")
        .arg("-c")
        .arg(SCRIPT)
        .arg("sh") // $0
        .arg(&root) // $1
        .arg(&zip_name) // $2
        .arg(&project_name); // $3
    for rel in &existing {
        cmd = cmd.arg(rel);
    }
    let output = host::run_command(&cmd, Some(project), None)?;

    task.report(2, Some(2), Some("完成"));

    match output.status {
        Some(0) => {
            let location = format!("~/Desktop/{project_name}/{zip_name}");
            host::notify(
                NotificationLevel::Info,
                "AWS File Export",
                &format!("导出成功 🚀\n文件位置: {location}"),
            );
            Ok(None)
        }
        Some(12) => {
            host::notify(NotificationLevel::Warning, "AWS File Export", "没有可打包的内容（文件可能不存在）。");
            Ok(None)
        }
        status => {
            let detail = last_line(&output.stderr).or_else(|| last_line(&output.stdout)).unwrap_or_default();
            host::notify(
                NotificationLevel::Error,
                "AWS File Export",
                &format!("导出失败（退出码 {status:?}）: {detail}"),
            );
            Ok(None)
        }
    }
}

/// Finds the AWS release directory inside the project, as a project-relative
/// path: first the usual locations, then (best effort) a marker-file search.
fn find_release_dir(project: &Project, root: &str) -> Result<Option<String>, Error> {
    for dir in ["release", "aws.release"] {
        if is_release_dir(project, dir) {
            return Ok(Some(dir.to_string()));
        }
    }
    // Release folders are often git-ignored, which hides them from the file
    // index; this search only helps when they are not.
    for marker in ["**/bin/conf/application-dev.yml", "**/bin/conf/server.xml", "**/bin/system.xml"] {
        for file in project.find_files(marker, 20)? {
            let Some(abs_dir) = marker_dir(&file, marker) else { continue };
            let rel = abs_dir
                .strip_prefix(root.trim_end_matches('/'))
                .map(|r| r.trim_start_matches('/').to_string())
                .unwrap_or_default();
            if !rel.is_empty() && is_release_dir(project, &rel) {
                return Ok(Some(rel));
            }
        }
    }
    Ok(None)
}

/// The directory holding a marker file found by `project_find`, as an absolute
/// path: `…/release/bin/conf/x.yml` with marker `**/bin/conf/x.yml` gives
/// `…/release`.
fn marker_dir(file: &str, marker: &str) -> Option<String> {
    let suffix = marker.strip_prefix("**/")?;
    let dir = file.strip_suffix(suffix)?.trim_end_matches('/');
    if dir.is_empty() { None } else { Some(dir.to_string()) }
}

/// An AWS release directory carries one of three well-known marker pairs
/// (AWS 7, 6 and 5 layouts), as in the original `PluginUtil.isReleaseDir`.
fn is_release_dir(project: &Project, dir: &str) -> bool {
    let exists = |rel: String| project.exists(&rel).unwrap_or(false);
    (exists(format!("{dir}/bin/conf/application-dev.yml")) && exists(format!("{dir}/bin/conf/bootstrap.yml")))
        || (exists(format!("{dir}/bin/conf/server.xml")) && exists(format!("{dir}/bin/lib/aws-license.jar")))
        || (exists(format!("{dir}/bin/system.xml")) && exists(format!("{dir}/bin/lib/aws.platform.jar")))
}

fn last_line(s: &str) -> Option<String> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).last().map(|l| l.chars().take(300).collect())
}

/// `yyyyMMdd_HH` in UTC, like the original plugin's timestamp (which used local
/// time; the sandboxed plugin cannot see the timezone).
fn utc_timestamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let hour = secs.rem_euclid(86_400) / 3600;
    format!("{y:04}{m:02}{d:02}_{hour:02}")
}

/// Howard Hinnant's `civil_from_days`: days since 1970-01-01 to (year, month, day).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

register_plugin!(AwsFileExport);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_of_known_epochs() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
        assert_eq!(civil_from_days(20_766), (2026, 11, 9));
    }

    #[test]
    fn marker_dir_extracts_release_root() {
        assert_eq!(
            marker_dir("/p/release/bin/conf/server.xml", "**/bin/conf/server.xml"),
            Some("/p/release".into())
        );
        assert_eq!(marker_dir("/p/bin/system.xml", "**/bin/system.xml"), Some("/p".into()));
    }

    #[test]
    fn command_ids_and_titles() {
        let e = EXPORTS.iter().find(|e| e.action_id == "30").unwrap();
        assert_eq!(e.command_id(), "export-30");
        assert_eq!(e.title(), "一键导出(流程运行PC-低版浏览器) (AWS7)");
        let e = EXPORTS.iter().find(|e| e.action_id == "20").unwrap();
        assert_eq!(e.title(), "一键导出(流程运行PC)");
    }

    #[test]
    fn all_command_ids_unique() {
        let mut ids: Vec<String> = EXPORTS.iter().map(|e| e.command_id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), EXPORTS.len());
    }
}