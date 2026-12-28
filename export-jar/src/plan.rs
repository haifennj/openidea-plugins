//! Maps selected project files onto jar entry names and finds the compiled
//! class directories for Java/Kotlin sources — the OpenIDEA port of the
//! original plugin's `ExportPacker`/`CommonUtils` logic, without PSI or IDEA
//! module APIs.
//!
//! Entry naming rules (a deliberate simplification of the original PsiPackage
//! logic, so results are predictable without a language server):
//! - files under a source root (`src/main/java`, `src/main/kotlin`,
//!   `src/test/java`, `src/test/kotlin`, `src/main/resources`,
//!   `src/test/resources`) keep their path relative to that root;
//! - any other file keeps its path relative to the nearest module root
//!   (`pom.xml` / `build.gradle` ancestor), else to the project root.

pub struct Fs<'a> {
    pub exists: Box<dyn Fn(&str) -> bool + 'a>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RootKind {
    JavaMain,
    JavaTest,
    ResourcesMain,
    ResourcesTest,
}

impl RootKind {
    pub fn is_test(self) -> bool {
        matches!(self, RootKind::JavaTest | RootKind::ResourcesTest)
    }
    fn is_java(self) -> bool {
        matches!(self, RootKind::JavaMain | RootKind::JavaTest)
    }
}

#[derive(Clone, Debug, Default)]
pub struct FilePlan {
    /// The file itself as a jar entry (name + source path), when it belongs in the jar.
    pub source_entry: Option<(String, String)>,
    /// For a `.java`/`.kt` file: the class stem to match (`Foo` -> `Foo*.class`).
    pub class_stem: Option<String>,
    /// The entry directory for the found class files (the package path).
    pub class_entry_dir: String,
    /// Output directories to search for that file's compiled classes.
    pub class_dirs: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub java: bool,
    pub class: bool,
    pub test: bool,
}

const ROOTS: &[(&str, RootKind)] = &[
    ("/src/main/java", RootKind::JavaMain),
    ("/src/main/kotlin", RootKind::JavaMain),
    ("/src/test/java", RootKind::JavaTest),
    ("/src/test/kotlin", RootKind::JavaTest),
    ("/src/main/resources", RootKind::ResourcesMain),
    ("/src/test/resources", RootKind::ResourcesTest),
];

/// (kind, module root, path relative to the source root) for a path inside a
/// source root; `None` otherwise.
fn classify(path: &str) -> Option<(RootKind, &str, &str)> {
    for (marker, kind) in ROOTS {
        if let Some(i) = path.rfind(marker) {
            let after = &path[i + marker.len()..];
            if after.is_empty() || after.starts_with('/') {
                return Some((*kind, &path[..i], after.trim_start_matches('/')));
            }
        }
    }
    None
}

/// The module root of a path inside a source root (the directory holding
/// `src/`), used to target the build at the selected modules.
pub fn source_module_root(path: &str) -> Option<String> {
    classify(path).map(|(_, module_root, _)| module_root.to_string())
}

pub fn plan_file(fs: &Fs, root: &str, path: &str, opts: Options) -> FilePlan {
    match classify(path) {
        Some((kind, module_root, rel)) => {
            if kind.is_test() && !opts.test {
                return FilePlan::default();
            }
            let is_source = rel.ends_with(".java") || rel.ends_with(".kt");
            let mut plan = FilePlan::default();
            if kind.is_java() {
                if is_source {
                    if opts.java {
                        plan.source_entry = Some((clean_entry(rel), path.to_string()));
                    }
                    if opts.class {
                        let (dir, stem) = split_source(rel);
                        plan.class_stem = Some(stem.to_string());
                        plan.class_entry_dir = dir.to_string();
                        plan.class_dirs = class_dirs(module_root, kind, dir);
                    }
                } else {
                    // A non-source file under a Java root (rare): export as-is.
                    plan.source_entry = Some((clean_entry(rel), path.to_string()));
                }
            } else {
                plan.source_entry = Some((clean_entry(rel), path.to_string()));
            }
            plan
        }
        None => {
            let module_root = module_root(fs, root, path);
            let rel = path.strip_prefix(&module_root).unwrap_or(path).trim_start_matches('/');
            FilePlan {
                source_entry: Some((clean_entry(rel), path.to_string())),
                ..FilePlan::default()
            }
        }
    }
}

/// `com/x/Foo.java` -> (`com/x`, `Foo`).
fn split_source(rel: &str) -> (&str, &str) {
    let stem = rel.rsplit_once('.').map(|(s, _)| s).unwrap_or(rel);
    match stem.rfind('/') {
        Some(i) => (&stem[..i], &stem[i + 1..]),
        None => ("", stem),
    }
}

/// Where the compiler puts the classes of a source root, relative to the
/// module root (Maven, Gradle, and IntelliJ's own `out/` layout).
fn class_dirs(module_root: &str, kind: RootKind, rel_dir: &str) -> Vec<String> {
    let bases: &[&str] = match kind {
        RootKind::JavaMain => {
            &["target/classes", "build/classes/java/main", "build/classes/kotlin/main", "out/production/classes"]
        }
        RootKind::JavaTest => {
            &["target/test-classes", "build/classes/java/test", "build/classes/kotlin/test", "out/test/classes"]
        }
        _ => return Vec::new(),
    };
    bases
        .iter()
        .map(|base| {
            if rel_dir.is_empty() {
                format!("{module_root}/{base}")
            } else {
                format!("{module_root}/{base}/{rel_dir}")
            }
        })
        .collect()
}

/// The nearest ancestor (or the file's own directory) holding a module marker;
/// the project root when there is none.
fn module_root(fs: &Fs, root: &str, path: &str) -> String {
    let root = root.trim_end_matches('/');
    let mut dir = match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => root.to_string(),
    };
    loop {
        if (fs.exists)(&format!("{dir}/pom.xml"))
            || (fs.exists)(&format!("{dir}/build.gradle"))
            || (fs.exists)(&format!("{dir}/build.gradle.kts"))
            || dir == root
            || dir.is_empty()
        {
            break;
        }
        dir = match dir.rfind('/') {
            Some(i) => dir[..i].to_string(),
            None => String::new(),
        };
    }
    if dir.is_empty() || !dir.starts_with(root) {
        root.to_string()
    } else {
        dir
    }
}

/// Slash-normalized entry name; `..` components are refused upstream by
/// `valid_entry`.
fn clean_entry(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches('/').to_string()
}

/// Whether an entry name is safe to place under the staging directory.
pub fn valid_entry(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.split('/').any(|c| c == ".." || c.is_empty())
        && !name.contains('\u{0}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fs_of<'a>(files: &'a [&'a str]) -> Fs<'a> {
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        Fs { exists: Box::new(move |p: &str| files.iter().any(|f| f == p)) }
    }

    const ROOT: &str = "/p";
    const ALL: Options = Options { java: true, class: true, test: true };

    #[test]
    fn java_file_keeps_package_path_and_finds_classes() {
        let fs = fs_of(&[]);
        let plan = plan_file(&fs, ROOT, "/p/app/src/main/java/com/x/Foo.java", ALL);
        assert_eq!(
            plan.source_entry,
            Some(("com/x/Foo.java".into(), "/p/app/src/main/java/com/x/Foo.java".into()))
        );
        assert_eq!(plan.class_stem.as_deref(), Some("Foo"));
        assert_eq!(plan.class_entry_dir, "com/x");
        assert_eq!(
            plan.class_dirs,
            vec![
                "/p/app/target/classes/com/x".to_string(),
                "/p/app/build/classes/java/main/com/x".to_string(),
                "/p/app/build/classes/kotlin/main/com/x".to_string(),
                "/p/app/out/production/classes/com/x".to_string(),
            ]
        );
    }

    #[test]
    fn java_option_off_keeps_classes_only() {
        let fs = fs_of(&[]);
        let plan = plan_file(&fs, ROOT, "/p/app/src/main/java/com/x/Foo.java", Options { java: false, class: true, test: false });
        assert!(plan.source_entry.is_none());
        assert_eq!(plan.class_stem.as_deref(), Some("Foo"));
    }

    #[test]
    fn test_sources_need_the_test_option() {
        let fs = fs_of(&[]);
        let path = "/p/app/src/test/java/com/x/FooTest.java";
        assert!(plan_file(&fs, ROOT, path, ALL).source_entry.is_some());
        let no_test = Options { java: true, class: true, test: false };
        assert!(plan_file(&fs, ROOT, path, no_test).source_entry.is_none());
    }

    #[test]
    fn resources_keep_relative_path() {
        let fs = fs_of(&[]);
        let plan = plan_file(&fs, ROOT, "/p/app/src/main/resources/mapper/a.xml", ALL);
        assert_eq!(plan.source_entry, Some(("mapper/a.xml".into(), "/p/app/src/main/resources/mapper/a.xml".into())));
        assert!(plan.class_stem.is_none());
    }

    #[test]
    fn other_files_are_relative_to_the_module_root() {
        let fs = fs_of(&["/p/app/pom.xml"]);
        let plan = plan_file(&fs, ROOT, "/p/app/docs/a.txt", ALL);
        assert_eq!(plan.source_entry, Some(("docs/a.txt".into(), "/p/app/docs/a.txt".into())));
    }

    #[test]
    fn other_files_fall_back_to_project_root() {
        let fs = fs_of(&[]);
        let plan = plan_file(&fs, ROOT, "/p/x/y.txt", ALL);
        assert_eq!(plan.source_entry, Some(("x/y.txt".into(), "/p/x/y.txt".into())));
    }

    #[test]
    fn source_module_root_is_the_src_parent() {
        assert_eq!(
            source_module_root("/p/app/src/main/java/com/x/Foo.java"),
            Some("/p/app".to_string())
        );
        assert_eq!(source_module_root("/p/app/docs/a.txt"), None);
    }

    #[test]
    fn entry_names_are_validated() {
        assert!(valid_entry("com/x/A.class"));
        assert!(!valid_entry("../x"));
        assert!(!valid_entry("/abs/x"));
        assert!(!valid_entry("a//b"));
        assert!(!valid_entry(""));
    }
}