//! CLI parsing fixtures: list expansion, boolean flags, unknown variables.

use compc_cli::args::CompcArgs;

fn parse(raw: &[&str]) -> CompcArgs {
    let owned: Vec<String> = raw.iter().map(|s| (*s).to_string()).collect();
    CompcArgs::parse(&owned).expect("parse")
}

#[test]
fn include_classes_split_and_repeat() {
    let parsed = parse(&[
        "-source-path=.",
        "-include-classes=com.acme.Foo,com.acme.Bar",
        "-include-classes+=com.acme.Baz",
        "-output=out.swc",
    ]);
    assert_eq!(
        parsed.include_classes,
        ["com.acme.Foo", "com.acme.Bar", "com.acme.Baz"]
    );
    assert_eq!(parsed.source_path, ["."]);
    assert_eq!(parsed.output.as_deref(), Some("out.swc"));
    assert!(!parsed.directory);
}

#[test]
fn directory_and_version_flags() {
    let parsed = parse(&["-directory=true", "-version"]);
    assert!(parsed.directory);
    assert!(parsed.version);
}

#[test]
fn namespace_pair_is_not_split() {
    let parsed = parse(&[
        "-compiler.namespaces.namespace+=http://acme.example.com/ns,ns-manifest.xml",
        "-include-namespaces+=http://acme.example.com/ns",
    ]);
    assert_eq!(
        parsed.namespaces,
        ["http://acme.example.com/ns,ns-manifest.xml"]
    );
    assert_eq!(parsed.include_namespaces, ["http://acme.example.com/ns"]);
}

#[test]
fn unknown_variable_is_an_error() {
    let owned: Vec<String> = vec!["-nope=1".to_string()];
    let error = CompcArgs::parse(&owned).expect_err("unknown");
    assert!(error.line.contains("unknown configuration variable 'nope'"));
    assert!(error.line.contains("Use 'compc -help'"));
}
