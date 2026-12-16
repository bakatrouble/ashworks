//! `--check` x `flex.toml` composition: every selected target is
//! checked through its own runner (applications via the `mxmlc`
//! check path, libraries via the `compc` runner with its port-only
//! `--check`), nothing is written, and aggregation stays the
//! project loop's fail-fast with the first failure's exit code
//! verbatim. Contract: `docs/workflow/toml-project.md` ("Check
//! mode") and `docs/workflow/check-mode.md`.

use std::path::{Path, PathBuf};

use super::project_toml_run::{base_args, run_args, scratch};

const APP_AS: &str = "package { import flash.display.Sprite; public class App extends Sprite { public function App() { super(); } } }\n";
const LIB_AS: &str = "package { public class Lib { public var v:int = 1; } }\n";
const BAD_AS: &str = "package { import flash.display.Sprite; import no.such.Alpha; import no.such.Beta; public class Bad extends Sprite { public function Bad() { super(); } } }\n";
const BAD2_AS: &str = "package { import flash.display.Sprite; import no.such.GammaApp; public class Bad2 extends Sprite { public function Bad2() { super(); } } }\n";
const SYN_LIB_AS: &str = "package { public class SynLib { public function broken( { } }\n";

fn write_app_lib(dir: &Path) {
    std::fs::write(dir.join("App.as"), APP_AS).expect("write App.as");
    std::fs::write(dir.join("Lib.as"), LIB_AS).expect("write Lib.as");
}

/// App + library project at `dir/flex.toml`; returns the project path.
fn app_lib_project(dir: &Path) -> PathBuf {
    let project = dir.join("flex.toml");
    std::fs::write(
        &project,
        "[[target]]\nname = \"app\"\nmain = \"App.as\"\noutput = \"app.swf\"\n\n[[target]]\nname = \"lib\"\nkind = \"library\"\nmain = \"Lib.as\"\noutput = \"lib.swc\"\n",
    )
    .expect("write flex.toml");
    project
}

fn project_args(dir: &Path, project: &Path, extra: &[&str]) -> Vec<String> {
    let mut args = base_args(dir);
    args.push(format!("--project={}", project.to_string_lossy()));
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args
}

#[test]
fn check_mode_checks_every_target_and_writes_nothing() {
    let dir = scratch("proj-check-all");
    write_app_lib(&dir);
    let project = app_lib_project(&dir);
    let (code, out, err) = run_args(&project_args(&dir, &project, &["--check"]));
    assert_eq!(code, 0, "stderr was: {err}");
    assert_eq!(err, "");
    // Both targets ran (one Loading line each); no output progress
    // lines, and neither output file exists.
    assert_eq!(
        out.matches("Loading configuration file").count(),
        2,
        "stdout was: {out}"
    );
    assert!(!out.contains("bytes)"), "stdout was: {out}");
    assert!(!dir.join("app.swf").exists());
    assert!(!dir.join("lib.swc").exists());
    // Control: the same project without --check writes both outputs.
    let (code, _, err) = run_args(&project_args(&dir, &project, &[]));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("app.swf").is_file());
    assert!(dir.join("lib.swc").is_file());
}

#[test]
fn check_mode_app_error_fails_fast_with_compile_exit_code() {
    let dir = scratch("proj-check-app-err");
    std::fs::write(dir.join("Bad.as"), BAD_AS).expect("write Bad.as");
    std::fs::write(dir.join("Bad2.as"), BAD2_AS).expect("write Bad2.as");
    let project = dir.join("flex.toml");
    std::fs::write(
        &project,
        "[[target]]\nname = \"bad\"\nmain = \"Bad.as\"\noutput = \"bad.swf\"\n\n[[target]]\nname = \"bad2\"\nmain = \"Bad2.as\"\noutput = \"bad2.swf\"\n",
    )
    .expect("write flex.toml");
    let (code, _, err) = run_args(&project_args(&dir, &project, &["--check"]));
    // Two undefined imports: exit == Error:-line count, exactly the
    // single-file check/compile code; fail-fast: the second target's
    // GammaApp error never appears.
    assert_eq!(code, 2, "stderr was: {err}");
    assert!(err.contains("no.such:Alpha"), "stderr was: {err}");
    assert!(err.contains("no.such:Beta"), "stderr was: {err}");
    assert!(!err.contains("GammaApp"), "stderr was: {err}");
    assert!(!dir.join("bad.swf").exists());
    assert!(!dir.join("bad2.swf").exists());
    // Control: normal compile aggregates identically (same code/stderr).
    let (norm_code, _, norm_err) = run_args(&project_args(&dir, &project, &[]));
    assert_eq!((norm_code, norm_err.as_str()), (code, err.as_str()));
}

#[test]
fn check_mode_library_error_fails_fast_and_writes_nothing() {
    let dir = scratch("proj-check-lib-err");
    std::fs::write(dir.join("SynLib.as"), SYN_LIB_AS).expect("write SynLib.as");
    std::fs::write(dir.join("Bad.as"), BAD_AS).expect("write Bad.as");
    let project = dir.join("flex.toml");
    std::fs::write(
        &project,
        "[[target]]\nname = \"syn\"\nkind = \"library\"\nmain = \"SynLib.as\"\noutput = \"syn.swc\"\n\n[[target]]\nname = \"bad\"\nmain = \"Bad.as\"\noutput = \"bad.swf\"\n",
    )
    .expect("write flex.toml");
    let (code, _, err) = run_args(&project_args(&dir, &project, &["--check"]));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("Syntax error"), "stderr was: {err}");
    // Fail-fast: the application target's errors never appear.
    assert!(!err.contains("Alpha"), "stderr was: {err}");
    assert!(!dir.join("syn.swc").exists());
    assert!(!dir.join("bad.swf").exists());
    // Control: normal compc compile of the library produces the
    // identical code and stderr (check keeps compc diagnostics).
    let (norm_code, _, norm_err) = run_args(&project_args(&dir, &project, &[]));
    assert_eq!((norm_code, norm_err.as_str()), (code, err.as_str()));
    assert!(!dir.join("syn.swc").exists());
}

#[test]
fn check_false_is_a_normal_project_compile() {
    let dir = scratch("proj-check-false");
    write_app_lib(&dir);
    let project = app_lib_project(&dir);
    let (code, _, err) = run_args(&project_args(&dir, &project, &["--check=false"]));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("app.swf").is_file());
    assert!(dir.join("lib.swc").is_file());
}

#[test]
fn check_mode_relaxes_multi_target_output_guard() {
    let dir = scratch("proj-check-output");
    write_app_lib(&dir);
    let project = app_lib_project(&dir);
    let cli_out = dir.join("x.swf").to_string_lossy().into_owned();
    // Inert in check mode: a shared CLI --output names nothing written,
    // so the multi-target guard does not fire.
    let (code, _, err) = run_args(&project_args(
        &dir,
        &project,
        &["--check", "--output", &cli_out],
    ));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(!dir.join("x.swf").exists());
    assert!(!dir.join("app.swf").exists());
    assert!(!dir.join("lib.swc").exists());
    // Control: without --check the guard still rejects it.
    let (code, _, err) = run_args(&project_args(&dir, &project, &["--output", &cli_out]));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("--output may only be used when the project resolves to a single target"),
        "stderr was: {err}"
    );
}

#[test]
fn check_mode_with_cli_filespec_and_project() {
    let dir = scratch("proj-check-filespec");
    write_app_lib(&dir);
    let project = app_lib_project(&dir);
    let main = dir.join("App.as").to_string_lossy().into_owned();
    let (code, _, err) = run_args(&project_args(&dir, &project, &["--check", &main]));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(!dir.join("app.swf").exists());
    assert!(!dir.join("lib.swc").exists());
}

#[test]
fn check_mode_works_with_auto_discovery_and_single_dash_spelling() {
    let dir = scratch("proj-check-auto");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).expect("create subdir");
    write_app_lib(&dir);
    let _project = app_lib_project(&dir);
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&sub).expect("chdir sub");
    let mut args = base_args(&dir);
    args.push("-check=true".to_string());
    let (code, _, err) = run_args(&args);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(!dir.join("app.swf").exists());
    assert!(!dir.join("lib.swc").exists());
}
