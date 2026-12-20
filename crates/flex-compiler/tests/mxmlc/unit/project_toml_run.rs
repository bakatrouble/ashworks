//! `ashworks.toml` end-to-end run tests: project-vs-flag equivalence,
//! precedence, discovery and sequential multi-target execution through
//! the public [`flex_compiler::mxmlc::cli::run`].

use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;

const TINY_AS: &str = "package\n{\nimport flash.display.Sprite;\npublic class TinyMain extends Sprite\n{\n    public function TinyMain() { super(); }\n}\n}\n";

pub(crate) fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

pub(crate) fn fixture_config() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Hermetic base args: explicit fixture config, no SDK flexlib needed.
pub(crate) fn base_args(dir: &Path) -> Vec<String> {
    vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture_config().to_string_lossy().into_owned(),
    ]
}

pub(crate) fn run_args(args: &[String]) -> (u8, String, String) {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

pub(crate) fn write_tiny(dir: &Path) {
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write TinyMain.as");
}

pub(crate) fn parse_swf(path: &Path) -> (Vec<u8>, (i32, i32, f32, Option<bool>)) {
    let bytes = std::fs::read(path).expect("read swf");
    let buf = swf::decompress_swf(&bytes[..]).expect("decompress");
    let movie = swf::parse_swf(&buf).expect("parse");
    let size = movie.header.stage_size();
    let attrs = movie.tags.iter().find_map(|tag| match tag {
        swf::Tag::FileAttributes(attrs) => {
            Some(attrs.contains(swf::FileAttributes::USE_NETWORK_SANDBOX))
        }
        _ => None,
    });
    let summary = (
        (size.x_max.get() - size.x_min.get()) / 20,
        (size.y_max.get() - size.y_min.get()) / 20,
        movie.header.frame_rate().to_f32(),
        attrs,
    );
    (buf.data.clone(), summary)
}

pub(crate) fn decompressed_diff_count(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

#[test]
fn project_compile_matches_flag_invocation() {
    let dir = scratch("proj-eq");
    write_tiny(&dir);
    std::fs::write(
        dir.join("ashworks.toml"),
        "[compiler]\nuse-network = false\ndefault-size = [800, 600]\ndefault-frame-rate = 30\n\n[[target]]\nname = \"app\"\nmain = \"TinyMain.as\"\noutput = \"TinyMain.swf\"\n",
    )
    .expect("write ashworks.toml");
    let out = dir.join("TinyMain.swf");
    let mut args = base_args(&dir);
    args.push("--project".to_string());
    args.push(dir.join("ashworks.toml").to_string_lossy().into_owned());
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    let (proj_buf, proj_summary) = parse_swf(&out);

    // Equivalent flag invocation to the same output path.
    let main = dir.join("TinyMain.as").to_string_lossy().into_owned();
    let mut flags = base_args(&dir);
    flags.extend(
        [
            "--use-network=false",
            "--default-size=800,600",
            "--default-frame-rate=30",
        ]
        .iter()
        .map(std::string::ToString::to_string),
    );
    flags.push("--output".to_string());
    flags.push(out.to_string_lossy().into_owned());
    flags.push(main.clone());
    let (code, _, err) = run_args(&flags);
    assert_eq!(code, 0, "stderr was: {err}");
    let (flag_buf, flag_summary) = parse_swf(&out);

    // Control: flag-vs-flag decompressed diff (driver nondeterminism).
    let (code, _, err) = run_args(&flags);
    assert_eq!(code, 0, "stderr was: {err}");
    let (control_buf, _) = parse_swf(&out);

    assert_eq!(proj_summary, (800, 600, 30.0, Some(false)));
    assert_eq!(proj_summary, flag_summary);
    assert_eq!(proj_buf.len(), flag_buf.len());
    let proj_diffs = decompressed_diff_count(&proj_buf, &flag_buf);
    let control_diffs = decompressed_diff_count(&flag_buf, &control_buf);
    assert!(
        proj_diffs <= control_diffs.max(64),
        "project-vs-flag diffs {proj_diffs}, flag-vs-flag control {control_diffs}"
    );
}

#[test]
fn cli_flags_beat_project_file() {
    let dir = scratch("proj-cli");
    write_tiny(&dir);
    std::fs::write(
        dir.join("ashworks.toml"),
        "[compiler]\ndefault-frame-rate = 12\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"proj.swf\"\n",
    )
    .expect("write ashworks.toml");
    let mut args = base_args(&dir);
    args.extend(
        [
            "--project",
            dir.join("ashworks.toml").to_string_lossy().as_ref(),
            "--default-frame-rate=30",
            "--output",
            dir.join("cli.swf").to_string_lossy().as_ref(),
        ]
        .iter()
        .map(std::string::ToString::to_string),
    );
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("cli.swf").is_file());
    assert!(!dir.join("proj.swf").exists());
    let (_, summary) = parse_swf(&dir.join("cli.swf"));
    assert_eq!(summary.2, 30.0);
}

#[test]
fn project_beats_flex_config_defaults() {
    let dir = scratch("proj-layer");
    write_tiny(&dir);
    let config = dir.join("layered-config.xml");
    std::fs::write(
        &config,
        "<?xml version=\"1.0\"?>\n<flex-config>\n<target-player>27.0</target-player>\n<default-frame-rate>10</default-frame-rate>\n<compiler><strict>true</strict><locale><locale-element>en_US</locale-element></locale></compiler>\n</flex-config>\n",
    )
    .expect("write config");
    std::fs::write(
        dir.join("ashworks.toml"),
        "[compiler]\ndefault-frame-rate = 30\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n",
    )
    .expect("write ashworks.toml");
    let layer_args = |extra: &[&str]| {
        let mut args = vec![
            "--flexlib".to_string(),
            dir.join("frameworks").to_string_lossy().into_owned(),
            "--load-config".to_string(),
            config.to_string_lossy().into_owned(),
        ];
        args.extend(extra.iter().map(std::string::ToString::to_string));
        args
    };
    // Control: flex-config default alone gives 10.
    let mut control = layer_args(&[]);
    control.push(dir.join("TinyMain.as").to_string_lossy().into_owned());
    let (code, _, err) = run_args(&control);
    assert_eq!(code, 0, "stderr was: {err}");
    let (_, control_summary) = parse_swf(&dir.join("TinyMain.swf"));
    assert_eq!(control_summary.2, 10.0);
    // Project file on top of the same config gives 30.
    let mut layered = layer_args(&[
        "--project",
        dir.join("ashworks.toml").to_string_lossy().as_ref(),
    ]);
    let (code, _, err) = run_args(&layered);
    assert_eq!(code, 0, "stderr was: {err}");
    let (_, layered_summary) = parse_swf(&dir.join("out.swf"));
    assert_eq!(layered_summary.2, 30.0);
    layered.clear();
}

#[test]
fn auto_discovery_from_parent_directory() {
    let dir = scratch("proj-auto");
    let sub = dir.join("sub").join("dir");
    std::fs::create_dir_all(&sub).expect("create subdir");
    write_tiny(&dir);
    std::fs::write(
        dir.join("ashworks.toml"),
        "[[target]]\nmain = \"TinyMain.as\"\noutput = \"auto.swf\"\n",
    )
    .expect("write ashworks.toml");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&sub).expect("chdir sub");
    let (code, _, err) = run_args(&base_args(&dir));
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, 0, "stderr was: {err}");
    // Output resolves against the project dir, not the subdir cwd.
    assert!(dir.join("auto.swf").is_file());
}

#[test]
fn no_project_anywhere_preserves_must_specify_target() {
    let dir = scratch("proj-none");
    std::fs::create_dir_all(dir.join("a").join("b")).expect("create dirs");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir.join("a").join("b")).expect("chdir deep");
    let (code, out, err) = run_to_string(&[]);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("a target file must be specified"),
        "stderr was: {err}"
    );
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );
}

#[test]
fn multi_target_compiles_sequentially_and_guards_output() {
    let dir = scratch("proj-multi");
    write_tiny(&dir);
    std::fs::write(
        dir.join("Other.as"),
        "package { import flash.display.Sprite; public class Other extends Sprite { public function Other() { super(); } } }\n",
    )
    .expect("write Other.as");
    let project = dir.join("ashworks.toml");
    std::fs::write(
        &project,
        "[compiler]\nuse-network = false\n\n[[target]]\nname = \"one\"\nmain = \"TinyMain.as\"\noutput = \"one.swf\"\n\n[[target]]\nname = \"two\"\nkind = \"library\"\nmain = \"Other.as\"\noutput = \"two.swf\"\n",
    )
    .expect("write ashworks.toml");
    let mut args = base_args(&dir);
    args.push("--project".to_string());
    args.push(project.to_string_lossy().into_owned());
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("one.swf").is_file());
    assert!(dir.join("two.swf").is_file());
    // A single CLI --output cannot name two outputs.
    let mut guarded = args.clone();
    guarded.push("--output".to_string());
    guarded.push(dir.join("x.swf").to_string_lossy().into_owned());
    let (code, _, err) = run_args(&guarded);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("--output may only be used when the project resolves to a single target"),
        "stderr was: {err}"
    );
}

#[test]
fn missing_project_file_and_defaults_only_modes() {
    let dir = scratch("proj-modes");
    write_tiny(&dir);
    let missing = dir.join("nope.toml");
    let mut args = base_args(&dir);
    args.push("--project".to_string());
    args.push(missing.to_string_lossy().into_owned());
    let (code, out, err) = run_args(&args);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("unable to open"), "stderr was: {err}");
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );

    // Defaults-only project + CLI file-spec compiles with the defaults.
    let defaults = dir.join("defaults.toml");
    std::fs::write(&defaults, "[compiler]\ndefault-frame-rate = 12\n").expect("write defaults");
    let mut args = base_args(&dir);
    args.push("--project".to_string());
    args.push(defaults.to_string_lossy().into_owned());
    args.push("--output".to_string());
    args.push(dir.join("def.swf").to_string_lossy().into_owned());
    args.push(dir.join("TinyMain.as").to_string_lossy().into_owned());
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    let (_, summary) = parse_swf(&dir.join("def.swf"));
    assert_eq!(summary.2, 12.0);

    // Defaults-only project without a file-spec has nothing to compile.
    let mut args = base_args(&dir);
    args.push(format!("--project={}", defaults.to_string_lossy()));
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("no [[target]] entries"), "stderr was: {err}");
}

#[test]
fn source_path_resolves_relative_to_project_dir() {
    let dir = scratch("proj-srcpath");
    let helper_dir = dir.join("src").join("helper");
    std::fs::create_dir_all(&helper_dir).expect("create src/helper");
    std::fs::write(
        helper_dir.join("Helper.as"),
        "package helper { public class Helper { public var value:int = 1; } }\n",
    )
    .expect("write Helper.as");
    std::fs::write(
        dir.join("Main.as"),
        "package { import flash.display.Sprite; import helper.Helper; public class Main extends Sprite { public function Main() { super(); var h:Helper = new Helper(); } } }\n",
    )
    .expect("write Main.as");
    let project = dir.join("ashworks.toml");
    std::fs::write(
        &project,
        "[compiler]\nsource-path = [\"src\"]\n\n[[target]]\nmain = \"Main.as\"\noutput = \"main.swf\"\n",
    )
    .expect("write ashworks.toml");
    // Run from a sibling cwd with no src/ of its own: resolution must
    // use the project dir, or the import cannot be found.
    let elsewhere = dir.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("create elsewhere");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&elsewhere).expect("chdir elsewhere");
    let mut args = base_args(&dir);
    args.push(format!("-project={}", project.to_string_lossy()));
    let (code, _, err) = run_args(&args);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("main.swf").is_file());
}

/// Slice 3a (map item 8): a project `jobs` reaches the driver
/// (an illegal value fails in reference style), and an explicit
/// CLI `-jobs` beats the project value entirely.
#[test]
fn project_jobs_reaches_driver_and_cli_jobs_beats_it() {
    let dir = scratch("proj-jobs");
    write_tiny(&dir);
    std::fs::write(
        dir.join("ashworks.toml"),
        "[compiler]\njobs = 0\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n",
    )
    .expect("write ashworks.toml");
    let project = dir.join("ashworks.toml");

    // Project value alone: driver rejects it, reference style.
    let mut args = base_args(&dir);
    args.push(format!("--project={}", project.to_string_lossy()));
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("variable jobs specifies illegal value '0'"),
        "stderr was: {err}"
    );
    assert!(!dir.join("out.swf").is_file());

    // CLI -jobs beats the project value: the illegal project
    // value is dropped and the compile succeeds.
    let mut args = base_args(&dir);
    args.push(format!("--project={}", project.to_string_lossy()));
    args.push("-jobs=4".to_string());
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("out.swf").is_file());
}

/// The `-j` short spelling also counts as an explicit CLI scalar
/// for project precedence.
#[test]
fn project_jobs_short_cli_spelling_beats_it() {
    let dir = scratch("proj-jobs-short");
    write_tiny(&dir);
    std::fs::write(
        dir.join("ashworks.toml"),
        "[compiler]\njobs = 0\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n",
    )
    .expect("write ashworks.toml");
    let mut args = base_args(&dir);
    args.push(format!(
        "--project={}",
        dir.join("ashworks.toml").to_string_lossy()
    ));
    args.push("-j=4".to_string());
    let (code, _, err) = run_args(&args);
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("out.swf").is_file());
}
