//! Builds the copy operations for "Export to Local", following the original
//! `Export2LocalDialog` logic: selected sources under `src/main/java` and
//! `src/main/resources` map onto that layout under the destination, their
//! compiled classes map onto `target/classes`, and anything else is copied
//! preserving its path relative to the module root.

pub struct Fs<'a> {
    pub exists: Box<dyn Fn(&str) -> bool + 'a>,
    pub is_dir: Box<dyn Fn(&str) -> bool + 'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A single file: `cp src dst`.
    File,
    /// A directory: its contents are copied into `dst`.
    Dir,
    /// Files matching `<src>*.class`, copied into `dst`.
    Glob,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Op {
    pub kind: Kind,
    pub src: String,
    pub dst: String,
}

const JAVA: &str = "/src/main/java";
const RES: &str = "/src/main/resources";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Java,
    Resources,
    Other,
}

pub fn build_plan(
    fs: &Fs,
    root: &str,
    project_name: &str,
    paths: &[String],
    dest: &str,
    java: bool,
    class: bool,
) -> Vec<Op> {
    let root = root.trim_end_matches('/');
    let dest = dest.trim_end_matches('/');
    let mut ops = Vec::new();
    for path in paths {
        let (module_root, origin, rel) = locate(fs, root, path);
        let mut module_name = basename(&module_root).to_string();
        if module_name == "aws.release" {
            module_name = "release".to_string();
        }
        if module_root == root {
            // The project's own module goes by the project name, as the IDEA
            // module did, even when the folder name differs.
            module_name = project_name.to_string();
        }
        let dest_module = format!("{dest}/{module_name}");
        match origin {
            Origin::Java => {
                if java {
                    push_copy(fs, &mut ops, format!("{path}"), format!("{dest_module}/src/main/java/{rel}"));
                }
                if class {
                    push_class(fs, &mut ops, &module_root, &rel, &dest_module);
                }
            }
            Origin::Resources => {
                if java {
                    push_copy(
                        fs,
                        &mut ops,
                        path.clone(),
                        format!("{dest_module}/src/main/resources/{rel}"),
                    );
                }
                if class {
                    push_copy(
                        fs,
                        &mut ops,
                        format!("{module_root}/target/classes/{rel}"),
                        format!("{dest_module}/target/classes/{rel}"),
                    );
                }
            }
            Origin::Other => {
                push_copy(fs, &mut ops, path.clone(), format!("{dest_module}/{rel}"));
            }
        }
    }
    ops
}

fn push_copy(fs: &Fs, ops: &mut Vec<Op>, src: String, dst: String) {
    let kind = if (fs.is_dir)(&src) { Kind::Dir } else { Kind::File };
    ops.push(Op { kind, src, dst });
}

/// Copies the compiled classes of one selected element under `src/main/java`:
/// for a `.java` file every `<Name>*.class` next to the package
/// (inner classes included), otherwise the class tree of `target/classes`.
fn push_class(fs: &Fs, ops: &mut Vec<Op>, module_root: &str, rel: &str, dest_module: &str) {
    if let Some(stem_path) = rel.strip_suffix(".java") {
        let (dir_rel, stem) = match stem_path.rfind('/') {
            Some(i) => (&stem_path[..i], &stem_path[i + 1..]),
            None => ("", stem_path),
        };
        let src = if dir_rel.is_empty() {
            format!("{module_root}/target/classes/{stem}")
        } else {
            format!("{module_root}/target/classes/{dir_rel}/{stem}")
        };
        let dst = if dir_rel.is_empty() {
            format!("{dest_module}/target/classes")
        } else {
            format!("{dest_module}/target/classes/{dir_rel}")
        };
        ops.push(Op { kind: Kind::Glob, src, dst });
    } else {
        push_copy(
            fs,
            ops,
            format!("{module_root}/target/classes/{rel}"),
            format!("{dest_module}/target/classes/{rel}"),
        );
    }
}

/// The module root of `path`, what kind of source tree it is in, and its
/// path relative to the module root. The module root is found from the
/// `src/main/...` marker, else from the nearest `pom.xml` / `build.gradle`
/// walking up, else the project root.
fn locate(fs: &Fs, root: &str, path: &str) -> (String, Origin, String) {
    for (marker, origin) in [(JAVA, Origin::Java), (RES, Origin::Resources)] {
        if let Some(i) = path.rfind(marker) {
            let after = &path[i + marker.len()..];
            if after.is_empty() || after.starts_with('/') {
                return (path[..i].to_string(), origin, after.trim_start_matches('/').to_string());
            }
        }
    }
    let mut dir = if (fs.is_dir)(path) { path.to_string() } else { parent(path).to_string() };
    loop {
        if (fs.exists)(&format!("{dir}/pom.xml"))
            || (fs.exists)(&format!("{dir}/build.gradle"))
            || (fs.exists)(&format!("{dir}/build.gradle.kts"))
            || dir == root
            || dir.is_empty()
        {
            break;
        }
        dir = parent(&dir).to_string();
    }
    if dir.is_empty() || !dir.starts_with(root) {
        dir = root.to_string();
    }
    let rel = path.strip_prefix(&dir).unwrap_or(path).trim_start_matches('/').to_string();
    (dir, Origin::Other, rel)
}

fn parent(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/",
        Some(i) => &trimmed[..i],
        None => "",
    }
}

fn basename(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fs_from<'a>(dirs: &'a [&'a str], files: &'a [&'a str]) -> Fs<'a> {
        let dirs: Vec<String> = dirs.iter().map(|d| d.to_string()).collect();
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        Fs {
            exists: Box::new(move |p: &str| files.iter().any(|f| f == p)),
            is_dir: Box::new(move |p: &str| dirs.iter().any(|d| d == p)),
        }
    }

    const ROOT: &str = "/p";

    #[test]
    fn java_file_maps_sources_and_classes() {
        let dirs = ["/p/app", "/p/app/src", "/p/app/src/main", "/p/app/src/main/java", "/p/app/src/main/java/com"];
        let files = ["/p/app/src/main/java/com/Foo.java", "/p/app/pom.xml"];
        let fs = fs_from(&dirs, &files);
        let ops = build_plan(
            &fs,
            ROOT,
            "p",
            &["/p/app/src/main/java/com/Foo.java".into()],
            "~/Desktop/p/out",
            true,
            true,
        );
        assert_eq!(
            ops,
            vec![
                Op {
                    kind: Kind::File,
                    src: "/p/app/src/main/java/com/Foo.java".into(),
                    dst: "~/Desktop/p/out/app/src/main/java/com/Foo.java".into(),
                },
                Op {
                    kind: Kind::Glob,
                    src: "/p/app/target/classes/com/Foo".into(),
                    dst: "~/Desktop/p/out/app/target/classes/com".into(),
                },
            ]
        );
    }

    #[test]
    fn resources_map_to_target_when_classes_selected() {
        let dirs = ["/p/app/src", "/p/app/src/main", "/p/app/src/main/resources"];
        let files = ["/p/app/src/main/resources/a.xml", "/p/app/build.gradle"];
        let fs = fs_from(&dirs, &files);
        let ops = build_plan(
            &fs,
            ROOT,
            "p",
            &["/p/app/src/main/resources/a.xml".into()],
            "/tmp/out",
            false,
            true,
        );
        assert_eq!(
            ops,
            vec![Op {
                kind: Kind::File,
                src: "/p/app/target/classes/a.xml".into(),
                dst: "/tmp/out/app/target/classes/a.xml".into(),
            }]
        );
    }

    #[test]
    fn other_files_keep_module_relative_path() {
        let dirs = ["/p/app"];
        let files = ["/p/app/pom.xml", "/p/app/readme.txt"];
        let fs = fs_from(&dirs, &files);
        let ops = build_plan(&fs, ROOT, "p", &["/p/app/readme.txt".into()], "/tmp/out", true, true);
        assert_eq!(
            ops,
            vec![Op {
                kind: Kind::File,
                src: "/p/app/readme.txt".into(),
                dst: "/tmp/out/app/readme.txt".into(),
            }]
        );
    }

    #[test]
    fn aws_release_module_is_renamed() {
        let dirs = ["/p/aws.release"];
        let files = ["/p/aws.release/pom.xml", "/p/aws.release/x.txt"];
        let fs = fs_from(&dirs, &files);
        let ops = build_plan(&fs, ROOT, "p", &["/p/aws.release/x.txt".into()], "/tmp/out", true, true);
        assert_eq!(ops[0].dst, "/tmp/out/release/x.txt");
    }

    #[test]
    fn module_root_falls_back_to_project_root() {
        let dirs = ["/p", "/p/x"];
        let files = ["/p/x/y.txt"];
        let fs = fs_from(&dirs, &files);
        let ops = build_plan(&fs, ROOT, "proj", &["/p/x/y.txt".into()], "/tmp/out", true, true);
        assert_eq!(
            ops,
            vec![Op {
                kind: Kind::File,
                src: "/p/x/y.txt".into(),
                dst: "/tmp/out/proj/x/y.txt".into(),
            }]
        );
    }

    #[test]
    fn selected_java_directory_copies_whole_trees() {
        let dirs = [
            "/p/app",
            "/p/app/src",
            "/p/app/src/main",
            "/p/app/src/main/java",
            "/p/app/src/main/java/com",
            "/p/app/target",
            "/p/app/target/classes",
            "/p/app/target/classes/com",
        ];
        let files = ["/p/app/pom.xml"];
        let fs = fs_from(&dirs, &files);
        let ops = build_plan(
            &fs,
            ROOT,
            "p",
            &["/p/app/src/main/java/com".into()],
            "/tmp/out",
            true,
            true,
        );
        assert_eq!(
            ops,
            vec![
                Op {
                    kind: Kind::Dir,
                    src: "/p/app/src/main/java/com".into(),
                    dst: "/tmp/out/app/src/main/java/com".into(),
                },
                Op {
                    kind: Kind::Dir,
                    src: "/p/app/target/classes/com".into(),
                    dst: "/tmp/out/app/target/classes/com".into(),
                },
            ]
        );
    }
}