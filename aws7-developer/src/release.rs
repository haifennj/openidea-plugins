//! Finds the AWS release directory inside the project, as the IntelliJ
//! plugin's `PluginUtil.isReleaseDir` did — OpenIDEA has no IDEA module model,
//! so the directory is recognised by its marker files.

use openidea_plugin::host::Project;

/// The release directory as a project-relative path (e.g. `release`).
pub fn find_release_dir(project: &Project, root: &str) -> Option<String> {
    for dir in ["release", "aws.release"] {
        if is_release_dir(project, dir) {
            return Some(dir.to_string());
        }
    }
    // Release folders are often git-ignored, which hides them from the file
    // index; this search only helps when they are not.
    for marker in ["**/bin/conf/application-dev.yml", "**/bin/conf/server.xml", "**/bin/system.xml"] {
        let Ok(files) = project.find_files(marker, 20) else { continue };
        for file in files {
            let Some(abs_dir) = marker_dir(&file, marker) else { continue };
            let rel = abs_dir
                .strip_prefix(root.trim_end_matches('/'))
                .map(|r| r.trim_start_matches('/').to_string())
                .unwrap_or_default();
            if !rel.is_empty() && is_release_dir(project, &rel) {
                return Some(rel);
            }
        }
    }
    None
}

/// The directory holding a marker file found by `find_files`, as an absolute
/// path: `…/release/bin/conf/x.yml` with marker `**/bin/conf/x.yml` gives
/// `…/release`.
fn marker_dir(file: &str, marker: &str) -> Option<String> {
    let suffix = marker.strip_prefix("**/")?;
    let dir = file.strip_suffix(suffix)?.trim_end_matches('/');
    if dir.is_empty() { None } else { Some(dir.to_string()) }
}

/// An AWS release directory carries one of three well-known marker pairs
/// (AWS 7, 6 and 5 layouts), as in the original `PluginUtil.isReleaseDir`.
pub fn is_release_dir(project: &Project, dir: &str) -> bool {
    let exists = |rel: String| project.exists(&rel).unwrap_or(false);
    (exists(format!("{dir}/bin/conf/application-dev.yml")) && exists(format!("{dir}/bin/conf/bootstrap.yml")))
        || (exists(format!("{dir}/bin/conf/server.xml")) && exists(format!("{dir}/bin/lib/aws-license.jar")))
        || (exists(format!("{dir}/bin/system.xml")) && exists(format!("{dir}/bin/lib/aws.platform.jar")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_dir_extracts_release_root() {
        assert_eq!(
            marker_dir("/p/release/bin/conf/server.xml", "**/bin/conf/server.xml"),
            Some("/p/release".into())
        );
        assert_eq!(marker_dir("/p/bin/system.xml", "**/bin/system.xml"), Some("/p".into()));
        assert_eq!(marker_dir("/p/release/bin/conf/server.xml", "**/bin/conf/x.yml"), None);
    }
}