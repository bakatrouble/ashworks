//! CLI tests: `run()` wiring, reference error shapes, filters.

use std::process::ExitCode;

fn run_cli(raw_args: &[&str]) -> (ExitCode, String, String) {
    let owned: Vec<String> = raw_args
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let code = ashworks_compat::asdoc::run(&owned, &mut stdout, &mut stderr);
    (code, stdout, stderr)
}

fn strs(args: &[&str]) -> Vec<String> {
    args.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn run_documents_widget_fixture() {
    let out = crate::scratch("cli-basic");
    let src_dir = crate::fixture("widget");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        src_dir.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-main-title",
        "TestDocs",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(stdout.contains("Documentation was created in "));
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("fullname='com.example:Widget'"));
    assert!(out.join("asdoc-model.json").exists());
    assert!(out.join("com/example/Widget.html").exists());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn run_without_inputs_mirrors_reference_error() {
    let (code, stdout, stderr) = run_cli(&[]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("Apache Flex ASDoc"));
    assert_eq!(
        stderr.lines().next(),
        Some("Error: must specify doc-sources, doc-classes, or doc-namespaces.")
    );
    assert!(stderr.contains("Use 'asdoc -help'"));
}

#[test]
fn source_path_alone_is_not_an_input_set() {
    let src_dir = crate::fixture("widget");
    let (code, _stdout, stderr) = run_cli(&["-source-path", src_dir.to_str().unwrap()]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stderr.contains("must specify doc-sources"));
}

#[test]
fn version_and_help_triggers() {
    let (code, stdout, _stderr) = run_cli(&["-version"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(stdout, "Version 4.16.1 build 20171115\n");
    let (code, stdout, _stderr) = run_cli(&["-help"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.starts_with("Apache Flex Compiler (asdoc)\n"));
    assert!(stdout.contains("-help [keyword] [...]"));
    let (code, stdout, _stderr) = run_cli(&["-help", "list"]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("-doc-sources [path-element] [...]"));
    assert!(stdout.contains("-compiler.library-path [path-element] [...]"));
}

#[test]
fn unknown_variable_and_positional_errors() {
    let (code, _stdout, stderr) = run_cli(&["-bogus-flag", "x"]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stderr.contains("unknown configuration variable 'bogus-flag'"));
    let (code, _stdout, stderr) = run_cli(&["somefile.as"]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stderr.contains("unknown configuration variable 'somefile.as'"));
}

#[test]
fn skip_xsl_writes_only_machine_readable_model() {
    let out = crate::scratch("cli-skipxsl");
    let src_dir = crate::fixture("widget");
    let (code, _stdout, stderr) = run_cli(&[
        "-ds",
        src_dir.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "-skip-xsl",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    assert!(out.join("toplevel.xml").exists());
    assert!(out.join("asdoc-model.json").exists());
    assert!(!out.join("index.html").exists());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn doc_classes_select_via_source_path_and_aliases() {
    let out = crate::scratch("cli-docclasses");
    let src_dir = crate::fixture("widget");
    let (code, _stdout, stderr) = run_cli(&[
        "-dc",
        "com.example.Base",
        "-source-path",
        src_dir.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(xml.contains("<classRec name='Base'"));
    assert!(!xml.contains("<classRec name='Widget'"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn exclude_classes_and_dependencies_validation() {
    let out = crate::scratch("cli-exclude");
    let src_dir = crate::fixture("widget");
    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src_dir.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
        "-exclude-classes",
        "com.example.Widget",
    ]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
    assert!(!xml.contains("<classRec name='Widget'"));
    assert!(xml.contains("<interfaceRec name='Widgetable'"));
    let _ = std::fs::remove_dir_all(&out);

    let (code, _stdout, stderr) = run_cli(&[
        "-doc-sources",
        src_dir.to_str().unwrap(),
        "-exclude-dependencies",
    ]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stderr.contains("exclude-dependencies can not be used with doc-sources."));
}

#[test]
fn parse_failure_aborts_before_output_and_fails_with_error_count() {
    let src = crate::scratch("cli-bad-src");
    std::fs::write(
        src.join("Broken.as"),
        "package q { public class Broken { public function f(:void {} }",
    )
    .unwrap();
    let out = crate::scratch("cli-bad-out");
    let (code, stdout, stderr) = run_cli(&[
        "-doc-sources",
        src.to_str().unwrap(),
        "-output",
        out.to_str().unwrap(),
    ]);
    // Reference: every syntax error is reported and compilation
    // aborts before output; exit code is the error count (3 here).
    assert_eq!(code, ExitCode::from(3), "stderr: {stderr}");
    assert!(
        stderr.contains("expecting identifier before colon."),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("expecting rightbrace before end of program."),
        "stderr: {stderr}"
    );
    assert!(!out.join("toplevel.xml").exists());
    assert!(!stdout.contains("Documentation was created in"));
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn repeated_runs_are_byte_identical() {
    let src_dir = crate::fixture("widget");
    let mut outputs = Vec::new();
    for tag in ["cli-det-a", "cli-det-b"] {
        let out = crate::scratch(tag);
        let argv = strs(&[
            "-doc-sources",
            src_dir.to_str().unwrap(),
            "-output",
            out.to_str().unwrap(),
        ]);
        let mut stdout = String::new();
        let mut stderr = String::new();
        let code = ashworks_compat::asdoc::run(&argv, &mut stdout, &mut stderr);
        assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
        let xml = std::fs::read_to_string(out.join("toplevel.xml")).unwrap();
        let json = std::fs::read_to_string(out.join("asdoc-model.json")).unwrap();
        outputs.push((xml, json));
        let _ = std::fs::remove_dir_all(&out);
    }
    assert_eq!(outputs[0], outputs[1]);
}
