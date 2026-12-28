//! The project name as OpenIDEA shows it, mirroring `ide-host`'s `ProjectInfo`:
//! `<project>/.openidea/settings.toml` `[general].project_name` (renamed in
//! Project Structure), else the workspace name when the root is a workspace
//! container (`.openidea/workspace.json`), else the folder name.
//!
//! The plugin API exposes only the project root, so the name is read from the
//! same two project files the IDE itself uses (both live inside the project).

use openidea_plugin::host;

pub struct NameInputs<'a> {
    pub folder: &'a str,
    pub custom: Option<String>,
    pub workspace: Option<WorkspaceInfo>,
}

pub struct WorkspaceInfo {
    pub name: String,
    pub is_container: bool,
}

/// The name OpenIDEA's window title would use (without the ", other-project"
/// suffix a multi-root workspace appends): the workspace name for a container
/// workspace, else the custom project name, else the folder name.
pub fn project_name(project: &host::Project, root: &str) -> String {
    let folder = root.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
    resolve(NameInputs {
        folder: &folder,
        custom: read_custom_name(project),
        workspace: read_workspace(project, root),
    })
}

fn resolve(inputs: NameInputs<'_>) -> String {
    let primary = inputs.custom.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| inputs.folder.to_string());
    match inputs.workspace {
        Some(ws) if ws.is_container => ws.name,
        _ => primary,
    }
}

fn read_custom_name(project: &host::Project) -> Option<String> {
    let text = project.read_file(".openidea/settings.toml").ok()?;
    parse_custom_name(&text)
}

fn read_workspace(project: &host::Project, root: &str) -> Option<WorkspaceInfo> {
    let text = project.read_file(".openidea/workspace.json").ok()?;
    parse_workspace(&text, root)
}

fn parse_custom_name(text: &str) -> Option<String> {
    let value: toml::Value = text.parse().ok()?;
    let general = value.get("general")?;
    // `Settings` serializes with `rename_all = "camelCase"`: the file key is
    // `projectName` (from File › Rename Project…); accept snake_case too.
    let name = general
        .get("projectName")
        .or_else(|| general.get("project_name"))?
        .as_str()?
        .trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn parse_workspace(text: &str, root: &str) -> Option<WorkspaceInfo> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = value.get("name")?.as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let projects: Vec<&str> = value
        .get("projects")
        .and_then(serde_json::Value::as_array)
        .map(|list| list.iter().filter_map(serde_json::Value::as_str).collect())
        .unwrap_or_default();
    let root = root.trim_end_matches('/');
    let is_container = projects.first().is_none_or(|p| p.trim_end_matches('/') != root);
    Some(WorkspaceInfo { name: name.to_string(), is_container })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve_with(custom: Option<&str>, workspace: Option<(&str, bool)>, folder: &str) -> String {
        resolve(NameInputs {
            folder,
            custom: custom.map(str::to_string),
            workspace: workspace.map(|(name, is_container)| WorkspaceInfo { name: name.to_string(), is_container }),
        })
    }

    #[test]
    fn falls_back_to_folder_name() {
        assert_eq!(resolve_with(None, None, "platform"), "platform");
    }

    #[test]
    fn custom_name_wins_over_folder() {
        assert_eq!(resolve_with(Some("My Project"), None, "platform"), "My Project");
    }

    #[test]
    fn blank_custom_name_is_ignored() {
        assert_eq!(resolve_with(Some("  "), None, "platform"), "platform");
    }

    #[test]
    fn container_workspace_name_wins() {
        assert_eq!(resolve_with(Some("My Project"), Some(("AWS7", true)), "platform"), "AWS7");
    }

    #[test]
    fn non_container_workspace_keeps_primary() {
        assert_eq!(resolve_with(Some("My Project"), Some(("AWS7", false)), "platform"), "My Project");
    }

    #[test]
    fn parses_custom_name_from_settings_toml() {
        assert_eq!(
            parse_custom_name("[general]\nprojectName = \"AWS7@7.1.GA\"\n"),
            Some("AWS7@7.1.GA".into())
        );
        assert_eq!(
            parse_custom_name("[general]\nproject_name = \"My Project\"\n"),
            Some("My Project".into())
        );
        assert_eq!(parse_custom_name("[general]\nprojectName = \"\"\n"), None);
        assert_eq!(parse_custom_name("[appearance]\ntheme = \"dark\"\n"), None);
        assert_eq!(parse_custom_name("not toml ["), None);
    }

    #[test]
    fn parses_workspace_container_state() {
        let root = "/p/platform";
        let container = r#"{"version":1,"name":"AWS7","projects":["/p/other"]}"#;
        assert_eq!(parse_workspace(container, root).map(|w| (w.name, w.is_container)), Some(("AWS7".into(), true)));
        let primary = r#"{"version":1,"name":"AWS7","projects":["/p/platform","/p/other"]}"#;
        assert_eq!(parse_workspace(primary, root).map(|w| (w.name, w.is_container)), Some(("AWS7".into(), false)));
        let empty = r#"{"version":1,"name":"AWS7","projects":[]}"#;
        assert_eq!(parse_workspace(empty, root).map(|w| w.is_container), Some(true));
    }
}