//! Export to Local — OpenIDEA port of the IntelliJ plugin `export2Local-Optimized`.
//!
//! Right-click selected files or folders in the project view and run
//! "Export to Local": a dialog asks for the destination and whether to include
//! Java sources and/or compiled classes, then the selection is copied with the
//! original layout (`<module>/src/main/java/...`, `<module>/src/main/resources/...`
//! and `<module>/target/classes/...`).
//!
//! The copies are performed by the system `cp` through `sh`, so compiled
//! output (normally git-ignored and hidden from the file APIs) and arbitrary
//! destination folders both work.

use std::time::{SystemTime, UNIX_EPOCH};

use openidea_plugin::host::{self, Command, Project};
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{Error, Invocation, NotificationLevel, Plugin, register_plugin};
use serde_json::{Value, json};

mod name;
mod plan;
use plan::{Fs, Kind, Op};

const VIEW: &str = "export";

#[derive(Default)]
pub struct ExportToLocal {
    session: Option<Session>,
}

struct Session {
    /// Absolute paths selected when the command ran.
    paths: Vec<String>,
    project_root: String,
    project_name: String,
    default_dest: String,
}

impl Plugin for ExportToLocal {
    fn run_command(&mut self, id: &str, ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        if id != "export-to-local" {
            return Err(Error::NotFound(format!("command {id}")));
        }
        let Some(project) = ctx.project() else {
            return Err("当前窗口没有打开的项目".into());
        };
        let paths = ctx.selected_paths();
        if paths.is_empty() {
            return Err("请在项目视图中选中要导出的文件或文件夹".into());
        }
        let root = project.root().map_err(|_| Error::Failed("读取项目路径失败".into()))?;
        let project_name = name::project_name(&project, &root);
        let default_dest = format!("~/Desktop/{project_name}/{project_name}@{}", utc_timestamp());
        self.session = Some(Session { paths, project_root: root, project_name, default_dest });
        host::reveal_view(VIEW)?;
        Ok(None)
    }
}

impl Views for ExportToLocal {
    fn render(&mut self, view: &str, _viewport: Option<Viewport>, _ctx: &Invocation) -> Result<View, Error> {
        if view != VIEW {
            return Err(Error::NotFound(view.into()));
        }
        // The dialog page draws itself; it keeps its own state.
        Ok(View::message("Export to Local"))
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
                    return self.reply(&json!({ "op": "done", "ok": false, "message": "当前窗口没有打开的项目" }));
                };
                self.reply_export(&msg, &project)
            }
            _ => Ok(()),
        }
    }
}

impl ExportToLocal {
    fn reply(&self, value: &Value) -> Result<(), Error> {
        host::post_view_message(VIEW, &value.to_string())
    }

    fn reply_init(&self) -> Result<(), Error> {
        let Some(session) = &self.session else {
            return self.reply(&json!({ "op": "error", "message": "会话已过期，请重新执行 Export to Local" }));
        };
        let files: Vec<Value> = session
            .paths
            .iter()
            .map(|p| {
                let rel = p
                    .strip_prefix(&session.project_root)
                    .map(|r| r.trim_start_matches('/').to_string())
                    .unwrap_or_else(|| p.clone());
                json!({ "path": p, "rel": rel })
            })
            .collect();
        self.reply(&json!({
            "op": "init",
            "dest": session.default_dest,
            "project": session.project_name,
            "files": files,
        }))
    }

    fn reply_browse(&self, msg: &Value) -> Result<(), Error> {
        let Some(session) = &self.session else {
            return self.reply(&json!({ "op": "error", "message": "会话已过期，请重新执行 Export to Local" }));
        };
        let current = msg
            .get("current")
            .and_then(Value::as_str)
            .map(str::to_string)
            .filter(|c| !c.trim().is_empty())
            .or_else(|| Some(session.default_dest.clone()));
        let picked = host::pick_directory("选择导出目录", current.as_deref())?;
        match picked {
            Some(path) => self.reply(&json!({ "op": "browsed", "path": path })),
            None => Ok(()),
        }
    }

    fn reply_export(&mut self, msg: &Value, project: &Project) -> Result<(), Error> {
        let Some(session) = &self.session else {
            return self.reply(&json!({ "op": "done", "ok": false, "message": "会话已过期，请重新执行 Export to Local" }));
        };
        let dest = msg.get("dest").and_then(Value::as_str).unwrap_or("").trim().trim_end_matches('/').to_string();
        if !(dest.starts_with('/') || dest.starts_with("~/")) {
            return self.reply(&json!({ "op": "done", "ok": false, "message": "请填写绝对路径（或以 ~/ 开头）" }));
        }
        let include_java = msg.get("java").and_then(Value::as_bool).unwrap_or(false);
        let include_class = msg.get("class").and_then(Value::as_bool).unwrap_or(false);
        if !include_java && !include_class {
            // Only "other files" would be copied; the original dialog did the same
            // silently, but saying so is friendlier.
        }

        let fs = Fs {
            exists: Box::new(|p: &str| project.exists(p).unwrap_or(false)),
            is_dir: Box::new(|p: &str| {
                project.stat(p).map(|s| s.kind == openidea_plugin::FileKind::Directory).unwrap_or(false)
            }),
        };
        let ops = plan::build_plan(
            &fs,
            &session.project_root,
            &session.project_name,
            &session.paths,
            &dest,
            include_java,
            include_class,
        );
        if ops.is_empty() {
            return self.reply(&json!({ "op": "done", "ok": false, "message": "没有可导出的内容，请勾选 Java 源码或 class" }));
        }

        let task = host::begin_task("Export to Local", false);
        task.report(0, None, Some("正在复制…"));
        let result = run_ops(&project, &ops);
        task.report(ops.len() as u32, Some(ops.len() as u32), Some("完成"));

        match result {
            Ok(report) if report.failed == 0 => {
                let message = format!("导出成功：{} 项 → {}", report.copied, dest);
                host::notify(NotificationLevel::Info, "Export to Local", &message);
                self.reply(&json!({ "op": "done", "ok": true, "message": message }))
            }
            Ok(report) => {
                let message = format!(
                    "导出完成：成功 {} 项，失败 {} 项{}{}",
                    report.copied,
                    report.failed,
                    if include_class { "（class 导出失败常见于项目尚未编译）" } else { "" },
                    report
                        .last_error
                        .as_ref()
                        .map(|e| format!("：{e}"))
                        .unwrap_or_default(),
                );
                host::notify(NotificationLevel::Warning, "Export to Local", &message);
                self.reply(&json!({ "op": "done", "ok": true, "message": message }))
            }
            Err(e) => self.reply(&json!({ "op": "done", "ok": false, "message": e.to_string() })),
        }
    }
}

struct Report {
    copied: u32,
    failed: u32,
    last_error: Option<String>,
}

/// `$0` sh; then triples `op src dst`. `~` in src/dst is expanded by `$HOME`.
/// Each failing copy prints `FAIL <src>: <reason>`; the script exits 1 if any
/// failed but keeps going through the rest.
const SCRIPT: &str = r#"
fail=0
copied=0
while [ $# -ge 3 ]; do
  op="$1"; src="$2"; dst="$3"; shift 3
  case "$src" in "~/"*) src="$HOME/${src#\~/}";; esac
  case "$dst" in "~/"*) dst="$HOME/${dst#\~/}";; esac
  case "$op" in
    file)
      if mkdir -p "$(dirname "$dst")" && cp -f "$src" "$dst" 2>/dev/null; then copied=$((copied+1)); else echo "FAIL $src"; fail=1; fi ;;
    dir)
      if mkdir -p "$dst" && cp -R "$src"/. "$dst"/ 2>/dev/null; then copied=$((copied+1)); else echo "FAIL $src"; fail=1; fi ;;
    glob)
      if mkdir -p "$dst" 2>/dev/null; then
        for f in "$src"*.class; do
          [ -e "$f" ] || continue
          if cp -f "$f" "$dst"/ 2>/dev/null; then copied=$((copied+1)); else echo "FAIL $f"; fail=1; fi
        done
      else echo "FAIL $src"; fail=1; fi ;;
    *) echo "FAIL unknown op $op"; fail=1 ;;
  esac
done
echo "COPIED $copied"
exit $fail
"#;

fn run_ops(project: &Project, ops: &[Op]) -> Result<Report, Error> {
    let mut cmd = Command::new("sh").arg("-c").arg(SCRIPT).arg("sh");
    for op in ops {
        let name = match op.kind {
            Kind::File => "file",
            Kind::Dir => "dir",
            Kind::Glob => "glob",
        };
        cmd = cmd.arg(name).arg(&op.src).arg(&op.dst);
    }
    let output = host::run_command(&cmd, Some(project), None)?;
    let mut report = Report {
        copied: parse_copied(&output.stdout).unwrap_or(0),
        failed: 0,
        last_error: None,
    };
    for line in output.stdout.lines().chain(output.stderr.lines()) {
        if let Some(src) = line.trim().strip_prefix("FAIL ") {
            report.failed += 1;
            report.last_error = Some(src.to_string());
        }
    }
    if output.status.is_none() || output.status == Some(0) {
        Ok(report)
    } else if report.failed > 0 {
        Ok(report)
    } else {
        Err(Error::Failed(format!(
            "复制失败（退出码 {:?}）：{}",
            output.status,
            last_line(&output.stderr).unwrap_or_default()
        )))
    }
}

fn parse_copied(stdout: &str) -> Option<u32> {
    stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("COPIED ")?.trim().parse().ok())
}

fn last_line(s: &str) -> Option<String> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).last().map(|l| l.chars().take(300).collect())
}

/// `yyyyMMdd_HH` in UTC (the sandboxed plugin cannot see the timezone).
fn utc_timestamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let hour = secs.rem_euclid(86_400) / 3600;
    format!("{y:04}{m:02}{d:02}_{hour:02}")
}

/// Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

register_plugin!(ExportToLocal, views);