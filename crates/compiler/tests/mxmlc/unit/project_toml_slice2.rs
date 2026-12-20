//! Slice 2 end-to-end tests: `--target <name>` selection and
//! library-kind routing through compc, through the public
//! [`flex_compiler::mxmlc::cli::run`] (helpers shared with `project_toml_run`).

use std::path::{Path, PathBuf};

use super::project_toml_run::{base_args, parse_swf, run_args, scratch, write_tiny};

/// Three named application targets in a fresh dir.
fn selection_project(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    write_tiny(&dir);
    for (class, file) in [("Other", "Other.as"), ("Third", "Third.as")] {
        std::fs::write(
            dir.join(file),
            format!("package {{ import flash.display.Sprite; public class {class} extends Sprite {{ public function {class}() {{ super(); }} }} }}\n"),
        )
        .expect("write source");
    }
    let project = dir.join("ashworks.toml");
    std::fs::write(
        &project,
        "[[target]]\nname = \"one\"\nmain = \"TinyMain.as\"\noutput = \"one.swf\"\n\n[[target]]\nname = \"two\"\nmain = \"Other.as\"\noutput = \"two.swf\"\n\n[[target]]\nname = \"three\"\nmain = \"Third.as\"\noutput = \"three.swf\"\n",
    )
    .expect("write ashworks.toml");
    (dir, project)
}

fn selection_args(dir: &Path, project: &Path, extra: &[String]) -> Vec<String> {
    let mut args = base_args(dir);
    args.push(format!("--project={}", project.display()));
    args.extend(extra.iter().cloned());
    args
}

/// `--target <name>` (repeatable) selects named targets in project
/// mode; unknown/duplicate/empty names fail before any compile with
/// exit 1. No `--target` compiles everything (pinned by
/// `project_toml_run::multi_target_compiles_sequentially_and_guards_output`).
#[test]
fn target_selection_runs_subsets() {
    // Single selection (explicit --project).
    let (dir, project) = selection_project("sel-one");
    let (code, _, err) = run_args(&selection_args(
        &dir,
        &project,
        &["--target".into(), "two".into()],
    ));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("two.swf").is_file());
    assert!(!dir.join("one.swf").exists() && !dir.join("three.swf").exists());

    // Multiple selections, CLI order reversed: file order compiles.
    let (dir, project) = selection_project("sel-multi");
    let extra = vec!["--target=three".to_string(), "--target=one".to_string()];
    let (code, _, err) = run_args(&selection_args(&dir, &project, &extra));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("one.swf").is_file() && dir.join("three.swf").is_file());
    assert!(!dir.join("two.swf").exists());
}

/// Unknown/duplicate/empty names fail before any compile, exit 1.
#[test]
fn target_selection_errors_before_compile() {
    // Unknown name: clean project-mode error, nothing compiles.
    let (dir, project) = selection_project("sel-unknown");
    let (code, out, err) = run_args(&selection_args(&dir, &project, &["--target=nope".into()]));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("unknown target 'nope'"), "stderr was: {err}");
    assert!(
        err.contains("available targets: one, two, three"),
        "stderr was: {err}"
    );
    assert!(
        out.contains("Apache Flex Compiler (mxmlc)"),
        "stdout was: {out}"
    );
    assert!(!dir.join("one.swf").exists() && !dir.join("two.swf").exists());

    // Duplicate CLI name and empty name fail the same way.
    let (dir, project) = selection_project("sel-dupe");
    let extra = vec!["--target=one".to_string(), "--target=one".to_string()];
    let (code, _, err) = run_args(&selection_args(&dir, &project, &extra));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("duplicate --target 'one'"),
        "stderr was: {err}"
    );
    assert!(!dir.join("one.swf").exists());
    let (code, _, err) = run_args(&selection_args(&dir, &project, &["--target=".to_string()]));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(err.contains("non-empty target name"), "stderr was: {err}");
}

/// Selection composes with a CLI `--output` (single resolved target)
/// and with auto-discovery; `--target` + file-spec is an error.
#[test]
fn target_selection_composition_rules() {
    // A selection resolving to one target allows a CLI --output.
    let (dir, project) = selection_project("sel-out");
    let extra = vec![
        "--target=two".to_string(),
        "--output".to_string(),
        dir.join("cli.swf").to_string_lossy().into_owned(),
    ];
    let (code, _, err) = run_args(&selection_args(&dir, &project, &extra));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("cli.swf").is_file() && !dir.join("two.swf").exists());

    // --target composes with auto-discovery (no --project flag).
    let (dir, _) = selection_project("sel-auto");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).expect("create subdir");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&sub).expect("chdir sub");
    let mut args = base_args(&dir);
    args.push("--target=three".to_string());
    let (code, _, err) = run_args(&args);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("three.swf").is_file() && !dir.join("one.swf").exists());

    // --target with a CLI file-spec is a project-mode shape error.
    let (dir, project) = selection_project("sel-filespec");
    let mut extra = vec!["--target=one".to_string()];
    extra.push(dir.join("TinyMain.as").to_string_lossy().into_owned());
    let (code, _, err) = run_args(&selection_args(&dir, &project, &extra));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("--target may not be combined with file-spec"),
        "stderr was: {err}"
    );
    assert!(!dir.join("one.swf").exists());
}

/// A `library` target routes through compc (SWC zip at the derived
/// `<main>.swc`), an `application` target still produces its SWF,
/// and `--target` selection composes with the routing.
#[test]
fn library_target_routes_through_compc() {
    let dir = scratch("proj-lib");
    write_tiny(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("create src");
    std::fs::write(
        dir.join("src").join("Lib.as"),
        "package { public class Lib {} }\n",
    )
    .expect("write Lib.as");
    let project = dir.join("ashworks.toml");
    std::fs::write(
        &project,
        "[compiler]\nsource-path = [\"src\"]\n\n[[target]]\nname = \"app\"\nmain = \"TinyMain.as\"\noutput = \"app.swf\"\n\n[[target]]\nname = \"lib\"\nkind = \"library\"\nmain = \"src/Lib.as\"\n",
    )
    .expect("write ashworks.toml");
    let (code, _, err) = run_args(&selection_args(&dir, &project, &[]));
    assert_eq!(code, 0, "stderr was: {err}");
    let _ = parse_swf(&dir.join("app.swf"));
    let swc = std::fs::read(dir.join("src").join("Lib.swc")).expect("derived .swc");
    assert_eq!(&swc[..2], b"PK", "library output is a SWC zip archive");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(swc)).expect("open swc zip");
    assert!(zip.by_name("catalog.xml").is_ok(), "compc catalog present");

    // Selection of only the library target rebuilds just the SWC.
    std::fs::remove_file(dir.join("app.swf")).expect("remove app swf");
    std::fs::remove_file(dir.join("src").join("Lib.swc")).expect("remove swc");
    let (code, _, err) = run_args(&selection_args(&dir, &project, &["--target=lib".into()]));
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(dir.join("src").join("Lib.swc").is_file());
    assert!(!dir.join("app.swf").exists());
}

/// A compc failure propagates its exit code and stops the sequential
/// run (existing project fail-fast semantics): the later application
/// target is not compiled.
#[test]
fn library_failure_fails_fast() {
    let dir = scratch("proj-lib-fail");
    write_tiny(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("create src");
    let project = dir.join("ashworks.toml");
    std::fs::write(
        &project,
        "[compiler]\nsource-path = [\"src\"]\n\n[[target]]\nname = \"lib\"\nkind = \"library\"\nmain = \"src/Missing.as\"\noutput = \"out.swc\"\n\n[[target]]\nname = \"app\"\nmain = \"TinyMain.as\"\noutput = \"app.swf\"\n",
    )
    .expect("write ashworks.toml");
    let (code, _, err) = run_args(&selection_args(&dir, &project, &[]));
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(
        err.contains("could not find source for class Missing"),
        "stderr was: {err}"
    );
    assert!(
        !dir.join("app.swf").exists(),
        "fail-fast: later target skipped"
    );
    assert!(!dir.join("out.swc").exists());
}
