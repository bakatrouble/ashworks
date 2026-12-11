//! `flex_config::compat` tests (moved from `src/compat.rs`, public API only).

use flex_config::compat::*;

#[test]
fn error_texts_match_reference_en() {
    assert_eq!(
        CompatError::namespace_missing_manifest("command line").to_reference_line(),
        "command line: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"
    );
    assert_eq!(
        CompatError::bad_frame_parameters("command line").to_reference_line(),
        "command line: Error: 'frames.frame' must have a label and at least one classname specified"
    );
    assert_eq!(
        CompatError::cannot_open("command line", "/nonexistent-manifest.xml").to_reference_line(),
        "command line: Error: unable to open '/nonexistent-manifest.xml'"
    );
    assert_eq!(
        CompatError::missing_rsl_url("command line").to_reference_line(),
        "command line: Error: configuration variable 'runtime-shared-library-path' requires a value for 'rsl-url'"
    );
    assert!(DIGESTS_NOT_WRITTEN_MSG.contains("2.0.1 compatibile SWC"));
}

#[test]
fn namespace_accumulates_per_uri_in_order() {
    let mut table = NamespaceTable::new();
    table
        .add_group(
            &[
                "library://a".to_string(),
                "one.xml".to_string(),
                "two.xml".to_string(),
            ],
            "command line",
        )
        .unwrap();
    // Same URI repeated appends.
    table
        .add_group(
            &["library://a".to_string(), "three.xml".to_string()],
            "command line",
        )
        .unwrap();
    table
        .add_group(
            &["library://b".to_string(), "b.xml".to_string()],
            "command line",
        )
        .unwrap();
    let uris: Vec<&String> = table.iter().map(|(u, _)| u).collect();
    assert_eq!(uris, vec!["library://a", "library://b"]);
    assert_eq!(
        table.manifests_for("library://a").unwrap(),
        &[
            "one.xml".to_string(),
            "two.xml".to_string(),
            "three.xml".to_string()
        ]
    );
    assert_eq!(table.manifest_count(), 4);
    // Fewer than 2 args is NamespaceMissingManifest.
    let err = table
        .add_group(&["only-uri".to_string()], "command line")
        .unwrap_err();
    assert_eq!(err.message, NAMESPACE_MISSING_MANIFEST_MSG);
}

#[test]
fn namespace_cli_value_needs_uri_plus_manifest() {
    let (uri, manifests) =
        NamespaceTable::parse_cli_value("http://x, a.xml, b.xml", "command line").unwrap();
    assert_eq!(uri, "http://x");
    assert_eq!(manifests, vec!["a.xml", "b.xml"]);
    let err = NamespaceTable::parse_cli_value("onlyOneArg", "command line").unwrap_err();
    assert_eq!(err.message, NAMESPACE_MISSING_MANIFEST_MSG);
}

#[test]
fn frame_args_are_label_first_with_tocolon() {
    let (label, classes) = parse_frame_args(
        &[
            "extra".to_string(),
            "com.example.One".to_string(),
            "mx.controls:Button".to_string(),
        ],
        "command line",
    )
    .unwrap();
    assert_eq!(label, "extra");
    assert_eq!(classes, vec!["com.example:One", "mx.controls:Button"]);
    let err = parse_frame_args(&["onlylabel".to_string()], "command line").unwrap_err();
    assert_eq!(err.message, bad_frame_parameters_msg("frames.frame"));
}

#[test]
fn tocolon_matches_reference_fold() {
    assert_eq!(to_colon("com.example.One"), "com.example:One");
    assert_eq!(to_colon("mx.controls:Button"), "mx.controls:Button");
    assert_eq!(to_colon("TopLevel"), "TopLevel");
}

#[test]
fn flexlib_resolution_order() {
    assert_eq!(resolve_flexlib(Some("/cli"), Some("/env")), "/cli");
    assert_eq!(
        resolve_flexlib(
            None,
            Some("/home/user/Applications/apache-flex-sdk-4.16.1-bin")
        ),
        "/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks"
    );
    assert_eq!(resolve_flexlib(None, None), ".");
    assert_eq!(
        default_config_path("/sdk/frameworks", "flex"),
        "/sdk/frameworks/flex-config.xml"
    );
    assert!(is_append_arg("+flexlib=/x"));
    assert!(!is_append_arg("-flexlib=/x"));
    assert_eq!(
        expand_config_token("${flexlib}/libs", "/sdk", "flex", "halo"),
        "/sdk/libs"
    );
}

#[test]
fn theme_and_movie_defaults_match_sdk() {
    assert_eq!(DEFAULT_FRAMEWORK, "halo");
    assert_eq!(DEFAULT_THEME, "themes/Spark/spark.css");
    assert_eq!(default_theme_for("/sdk"), "/sdk/themes/Spark/spark.css");
    assert_eq!(DEFAULT_BACKGROUND_COLOR, "0xFFFFFF");
    assert_eq!(DEFAULT_FRAME_RATE, "24");
    assert_eq!(DEFAULT_SIZE, ("500", "375"));
    assert_eq!(DEFAULT_SCRIPT_LIMITS, ("1000", "60"));
}

#[test]
fn properties_parse_comments_continuations_escapes() {
    let text = "# comment\n! bang\ntitle=Hello\\u0020World\nmulti=one\\\n   two\nkeyonly\n";
    let pairs = parse_properties(text);
    assert_eq!(
        pairs,
        vec![
            ("title".to_string(), "Hello World".to_string()),
            ("multi".to_string(), "onetwo".to_string()),
            ("keyonly".to_string(), String::new()),
        ]
    );
    assert!(NoI18n.bundle_for("a", "b", "en_US").is_none());
}
