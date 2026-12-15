//! `flex.toml` schema tests: parse/validation errors, defaults merging
//! and the exact argv a resolved target compiles with. End-to-end run
//! tests live in `project_toml_run`.

use std::path::Path;

use mxmlc_cli::cli::project::{compile_one_argv, parse_project_str};

#[test]
fn schema_merges_defaults_under_target() {
    let text = "\
[project]\nname = \"demo\"\n\n[compiler]\ndebug = false\nsource-path = [\"src\"]\nstrict = true\n\n[[target]]\nname = \"lib\"\nkind = \"library\"\nmain = \"src/Lib.as\"\noutput = \"bin/Lib.swc\"\ncompiler = { debug = true, source-path = [\"extra\"] }\n";
    let file = parse_project_str(text).expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    assert_eq!(targets.len(), 1);
    let target = &targets[0];
    assert_eq!(target.kind.as_str(), "library");
    assert_eq!(target.main, "/proj/src/Lib.as");
    assert_eq!(target.output.as_deref(), Some("/proj/bin/Lib.swc"));
    // Scalar: target wins. List: defaults then target (Java merge).
    assert_eq!(target.compiler.debug, Some(true));
    assert_eq!(target.compiler.strict, Some(true));
    assert_eq!(
        target.compiler.source_path,
        vec!["/proj/src".to_string(), "/proj/extra".to_string()]
    );
}

#[test]
fn compile_one_argv_is_the_equivalent_flag_invocation() {
    let text = "\
[compiler]\nuse-network = false\ndefault-size = [800, 600]\ndefault-frame-rate = 30\nload-config = [\"extra.xml\"]\nframes = [{ label = \"extra\", classes = [\"Foo\", \"Bar\"] }]\n\n[[target]]\nmain = \"TinyMain.as\"\noutput = \"out.swf\"\n";
    let file = parse_project_str(text).expect("parse");
    let targets = file.resolved_targets(Path::new("/proj"));
    assert_eq!(
        compile_one_argv(&targets[0]),
        vec![
            "--load-config=/proj/extra.xml",
            "--use-network=false",
            "--default-size=800,600",
            "--default-frame-rate=30",
            "--frames.frame=extra,Foo,Bar",
            "--output=/proj/out.swf",
            "/proj/TinyMain.as",
        ]
    );
}

#[test]
fn unknown_key_is_hard_error_naming_key_with_line() {
    let text = "[project]\nname = \"x\"\n\n[[target]]\nmain = \"TinyMain.as\"\nbogus-key = 1\n";
    let error = parse_project_str(text).expect_err("unknown key");
    assert!(error.message.contains("bogus-key"), "{}", error.message);
    assert_eq!(error.line, Some(6));
    // Nested compiler table and root get the same treatment.
    let nested = "[[target]]\nmain = \"TinyMain.as\"\ncompiler = { bogus = 1 }\n";
    let error = parse_project_str(nested).expect_err("unknown nested key");
    assert!(error.message.contains("bogus"), "{}", error.message);
    let root = "wat = 1\n";
    let error = parse_project_str(root).expect_err("unknown root key");
    assert!(error.message.contains("wat"), "{}", error.message);
}

#[test]
fn type_error_carries_toml_line() {
    let text = "[compiler]\ndebug = \"yes\"\n\n[[target]]\nmain = \"TinyMain.as\"\n";
    let error = parse_project_str(text).expect_err("type error");
    assert!(error.message.contains("boolean"), "{}", error.message);
    assert_eq!(error.line, Some(2));
}

#[test]
fn structural_validation_rejects_duplicates_and_bad_frames() {
    let dup_name =
        "[[target]]\nname = \"a\"\nmain = \"A.as\"\n[[target]]\nname = \"a\"\nmain = \"B.as\"\n";
    let error = parse_project_str(dup_name).expect_err("dup name");
    assert!(
        error.message.contains("duplicate target name 'a'"),
        "{}",
        error.message
    );
    let dup_output = "[[target]]\nmain = \"A.as\"\noutput = \"x.swf\"\n[[target]]\nmain = \"B.as\"\noutput = \"x.swf\"\n";
    let error = parse_project_str(dup_output).expect_err("dup output");
    assert!(
        error.message.contains("duplicate target output 'x.swf'"),
        "{}",
        error.message
    );
    let bad_frame =
        "[compiler]\nframes = [{ label = \"x\", classes = [] }]\n[[target]]\nmain = \"A.as\"\n";
    let error = parse_project_str(bad_frame).expect_err("bad frame");
    assert!(
        error.message.contains("at least one class"),
        "{}",
        error.message
    );
    let bad_size = "[compiler]\ndefault-size = [800]\n[[target]]\nmain = \"A.as\"\n";
    let error = parse_project_str(bad_size).expect_err("bad size");
    assert!(error.message.contains("default-size"), "{}", error.message);
}
