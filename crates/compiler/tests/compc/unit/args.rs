//! CLI parsing fixtures: list expansion, boolean flags, unknown variables.

use ash_compiler::compc::args::CompcInvocation;

fn parse(raw: &[&str]) -> CompcInvocation {
    let owned: Vec<String> = raw.iter().map(|s| (*s).to_string()).collect();
    CompcInvocation::parse(&owned).expect("parse")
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
fn locale_occurrences_preserve_alias_interleave_and_append() {
    // Reference `compc -dump-config` (4.16.1): buffer order is argv
    // order across both spellings; `+=` marks append. The parsed
    // flat list keeps argv order too, but only the scan keeps the
    // append flags the shared fold needs.
    let parsed = parse(&[
        "-locale=fr_FR,de_DE",
        "-compiler.locale+=ja_JP",
        "-locale",
        "es_ES",
    ]);
    assert_eq!(parsed.cli_locales(), ["fr_FR", "de_DE", "ja_JP", "es_ES"]);
    let occurrences = parsed.locale_occurrences().expect("occurrences");
    assert_eq!(
        occurrences,
        vec![
            ash_config::LocaleOccurrence::plain(vec!["fr_FR".to_string(), "de_DE".to_string()]),
            ash_config::LocaleOccurrence::appended(vec!["ja_JP".to_string()]),
            ash_config::LocaleOccurrence::plain(vec!["es_ES".to_string()]),
        ]
    );
    // Fold over a file layer [en_US]: the first plain occurrence
    // discards it; later occurrences prepend in commit order.
    assert_eq!(
        ash_config::fold_locale_layer(&["en_US".to_string()], &occurrences),
        ["es_ES", "ja_JP", "fr_FR", "de_DE"]
    );
    // Bare `-locale` scans as one empty (reset) occurrence, the
    // reference clear behavior.
    let bare = parse(&["-locale", "-output=o.swc"]);
    assert_eq!(
        bare.locale_occurrences(),
        Some(vec![ash_config::LocaleOccurrence::plain(vec![])])
    );
}

#[test]
fn unknown_variable_is_an_error() {
    let owned: Vec<String> = vec!["-nope=1".to_string()];
    let error = CompcInvocation::parse(&owned).expect_err("unknown");
    assert!(error.line.contains("unknown configuration variable 'nope'"));
    assert!(error.line.contains("Use 'compc -help'"));
}

#[test]
fn space_form_bool_never_consumes_next_token() {
    // Java `CommandLineConfigurator` booleans take no space-separated
    // value (`CommandLineConfigurator.java:219-223`): `-debug false`
    // sets debug true and `false` is a bare token (ignored by compc).
    let parsed = parse(&["-debug", "false", "-directory", "-output=o.swc"]);
    assert_eq!(parsed.debug, Some(true));
    assert!(parsed.directory);
    assert_eq!(parsed.output.as_deref(), Some("o.swc"));
}

#[test]
fn duplicate_scalar_is_single_set_error() {
    // Java `ConfigurationBuffer.storeValue`
    // (`ConfigurationBuffer.java:304-307`): a non-multiple variable set
    // twice from the command line is `IllegalMultipleSet`.
    let owned: Vec<String> = vec!["-output=a.swc".to_string(), "-output=b.swc".to_string()];
    let error = CompcInvocation::parse(&owned).expect_err("duplicate output");
    assert!(
        error
            .line
            .contains("configuration variable 'output' must only be set once"),
        "line: {}",
        error.line
    );
    assert!(error.line.contains("Use 'compc -help'"));
}

#[test]
fn short_aliases_parse() {
    // Java aliases (`CompcConfiguration.java:56-61`): `ic`/`if`/`is`.
    let parsed = parse(&[
        "-ic=com.acme.Foo",
        "-if=GREETING,data/greeting.txt",
        "-is=com",
        "-output=o.swc",
    ]);
    assert_eq!(parsed.include_classes, ["com.acme.Foo"]);
    assert_eq!(parsed.include_files, ["GREETING,data/greeting.txt"]);
    assert_eq!(parsed.include_sources, ["com"]);
}

#[test]
fn missing_scalar_value_is_argument_count_error() {
    // Java `IncorrectArgumentCount`
    // (`ConfigurationException_en.properties:25`, thrown at
    // `CommandLineConfigurator.java:295`).
    let owned: Vec<String> = vec!["-output".to_string()];
    let error = CompcInvocation::parse(&owned).expect_err("missing value");
    assert!(
        error
            .line
            .contains("configuration variable 'output' expected 1 argument(s), got 0"),
        "line: {}",
        error.line
    );
}

#[test]
fn invalid_bool_value_message_preserved() {
    let owned: Vec<String> = vec!["-debug=maybe".to_string()];
    let error = CompcInvocation::parse(&owned).expect_err("invalid bool");
    assert!(
        error
            .line
            .contains("invalid value 'maybe' for configuration variable 'debug'"),
        "line: {}",
        error.line
    );
}

#[test]
fn short_o_forms_parse() {
    let parsed = parse(&["-o=o.swc"]);
    assert_eq!(parsed.output.as_deref(), Some("o.swc"));
    let parsed = parse(&["-o", "o2.swc"]);
    assert_eq!(parsed.output.as_deref(), Some("o2.swc"));
}

#[test]
fn space_form_scalars_still_parse() {
    let parsed = parse(&["-output", "o.swc", "-include-classes", "com.acme.Foo"]);
    assert_eq!(parsed.output.as_deref(), Some("o.swc"));
    assert_eq!(parsed.include_classes, ["com.acme.Foo"]);
}
