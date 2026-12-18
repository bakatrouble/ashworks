//! Shared test helpers: temp fixtures, env-guarded port runs and
//! semantic SWC summaries (parity is behavioral, not byte-level).

use std::path::{Path, PathBuf};

/// Temp directory removed on drop (best-effort chmod first).
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("copylocale-unit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("scratch dir");
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        chmod_tree(&self.path);
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub fn chmod_tree(path: &Path) {
    let _ = std::fs::metadata(path).map(|_| ());
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            if !meta.file_type().is_symlink() {
                let mode = if meta.is_dir() { 0o755 } else { 0o644 };
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
            }
        }
    }
    if path.is_dir()
        && let Ok(entries) = std::fs::read_dir(path)
    {
        for entry in entries.flatten() {
            chmod_tree(&entry.path());
        }
    }
}

/// Real binary SDK checkout (`$FLEX_HOME` or the standard sibling
/// install, as in the other small-tool tests).
pub fn reference_sdk() -> Option<PathBuf> {
    if let Ok(home) = std::env::var("FLEX_HOME") {
        let candidate = PathBuf::from(&home);
        if candidate.join("frameworks/flex-config.xml").is_file() {
            return Some(candidate);
        }
    }
    let manifest = golden_harness::corpus::manifest_dir();
    let candidate = manifest.join("../../../../Applications/apache-flex-sdk-4.16.1-bin");
    candidate
        .join("frameworks/flex-config.xml")
        .is_file()
        .then_some(candidate)
}

/// Fake SDK root: writable `frameworks/projects` + `frameworks/locale`,
/// everything else symlinked from the reference SDK, `flex-config.xml`
/// copied.
pub fn build_fixture(sdk: &Path, tag: &str) -> TempDir {
    let dir = TempDir::new(tag);
    let frameworks = dir.path.join("frameworks");
    std::fs::create_dir_all(&frameworks).expect("frameworks dir");
    std::fs::copy(
        sdk.join("frameworks/flex-config.xml"),
        frameworks.join("flex-config.xml"),
    )
    .expect("copy flex-config.xml");
    for entry in std::fs::read_dir(sdk.join("frameworks"))
        .expect("list sdk frameworks")
        .flatten()
    {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if matches!(name_str.as_ref(), "projects" | "locale" | "flex-config.xml") {
            continue;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(entry.path(), frameworks.join(&name))
            .expect("symlink framework entry");
    }
    std::fs::create_dir_all(dir.path.join("frameworks/projects")).expect("projects dir");
    std::fs::create_dir_all(dir.path.join("frameworks/locale")).expect("locale dir");
    dir
}

pub fn add_project(root: &Path, project: &str, locale: &str) -> PathBuf {
    let dir = root
        .join("frameworks/projects")
        .join(project)
        .join("bundles")
        .join(locale);
    std::fs::create_dir_all(&dir).expect("bundle locale dir");
    dir
}

pub fn standard_project(root: &Path, project: &str, locale: &str) {
    let en_us = add_project(root, project, locale);
    std::fs::write(en_us.join("core.properties"), "hello=Hello\n").expect("core");
    std::fs::write(en_us.join("other.properties"), "bye=Bye\n").expect("other");
    std::fs::write(en_us.join("notes.txt"), "plain text\n").expect("notes");
    let sub = en_us.join("sub");
    std::fs::create_dir_all(&sub).expect("sub");
    std::fs::write(sub.join("deep.properties"), "deep=Deep\n").expect("deep");
}

pub struct RunResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Port binary run with controlled environment (`copylocale` CLI).
pub fn run_port_env(
    sdk_root: Option<&Path>,
    extra_env: &[(&str, Option<&str>)],
    args: &[&str],
) -> RunResult {
    let mut cmd =
        std::process::Command::new(golden_harness::corpus::bin_exe("CARGO_BIN_EXE_copylocale"));
    cmd.args(args)
        .env_remove("FLEX_HOME")
        .env_remove("JAVA_TOOL_OPTIONS")
        .env_remove("JDK_JAVA_OPTIONS")
        .env_remove("_JAVA_OPTIONS");
    if let Some(root) = sdk_root {
        cmd.env("FLEX_HOME", root);
    }
    for (key, value) in extra_env {
        match value {
            Some(v) => {
                cmd.env(key, v);
            }
            None => {
                cmd.env_remove(key);
            }
        }
    }
    let output = cmd.output().expect("spawn copylocale binary");
    RunResult {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Port binary run with `FLEX_HOME=<sdk_root>`.
pub fn run_port(sdk_root: &Path, args: &[&str]) -> RunResult {
    run_port_env(Some(sdk_root), &[], args)
}

/// Mask `(N bytes)` in compc output (the byte count is not part of
/// behavioral compatibility).
pub fn normalize_output(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if line.contains(" (") && line.trim_end().ends_with(" bytes)") {
            let trimmed = line.trim_end_matches('\n');
            if let Some(open) = trimmed.rfind(" (") {
                let head = &trimmed[..open];
                let newline = if line.ends_with('\n') { "\n" } else { "" };
                out.push_str(head);
                out.push_str(" (N bytes)");
                out.push_str(newline);
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

/// Recursive relative-path + content snapshot of a directory tree.
pub fn tree_snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<_> = match std::fs::read_dir(dir) {
            Ok(iter) => iter.flatten().collect(),
            Err(_) => return,
        };
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                out.push((format!("{rel}/"), Vec::new()));
                walk(root, &path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                out.push((rel, bytes));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

/// Semantic summary of a compiled SWC: entry names, `.properties`
/// bytes, sorted catalog scripts (name/defs/deps/checksum), catalog
/// file paths, and DoABC payload names.
pub fn swc_summary(path: &Path) -> String {
    use std::fmt::Write as _;
    use std::io::Read as _;
    let mut out = String::new();
    let file = std::fs::File::open(path).expect("open swc");
    let mut zip = zip::ZipArchive::new(file).expect("zip swc");
    let mut names: Vec<String> = (0..zip.len())
        .map(|i| {
            zip.by_index(i)
                .expect("entry")
                .name()
                .expect("name")
                .into_owned()
        })
        .collect();
    names.sort();
    let _ = writeln!(out, "entries={names:?}");
    let catalog_xml = {
        let mut entry = zip.by_name("catalog.xml").expect("catalog.xml");
        let mut s = String::new();
        entry.read_to_string(&mut s).expect("read catalog");
        s
    };
    for name in &names {
        if name.ends_with(".properties") {
            let mut entry = zip.by_name(name).expect("props entry");
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("read props");
            let _ = writeln!(out, "props {name} {:?}", String::from_utf8_lossy(&bytes));
        }
    }
    let archive = flex_swc::SwcArchive::open(path).expect("archive");
    let catalog = archive.parse_catalog().expect("parse catalog");
    let mut scripts: Vec<String> = Vec::new();
    for lib in catalog.libraries.values() {
        for script in &lib.scripts {
            let mut defs = script.defs.clone();
            defs.sort();
            let mut dep_list: Vec<(String, String)> = script
                .deps
                .iter()
                .map(|d| (d.id.clone(), d.dep_type.clone().unwrap_or_default()))
                .collect();
            dep_list.sort();
            scripts.push(format!(
                "script {} defs={defs:?} deps={dep_list:?} checksum={:?}",
                script.name, script.signature_checksum
            ));
        }
    }
    scripts.sort();
    for s in scripts {
        out.push_str(&s);
        out.push('\n');
    }
    let mut files: Vec<String> = catalog.files.keys().cloned().collect();
    files.sort();
    let _ = writeln!(out, "catalog_files={files:?}");
    let mut payloads: Vec<String> = archive
        .library_bytes(flex_swc::LIBRARY_SWF)
        .map_or_else(Vec::new, flex_swc::library_script_payloads)
        .into_iter()
        .map(|(name, data)| format!("{name}:{}", data.len()))
        .collect();
    payloads.sort();
    let _ = writeln!(out, "swf_abcs={payloads:?}");
    let _ = catalog_xml;
    out
}
