//! Regression tests for the strict config walker (`flex-config::strict`).

use flex_config::strict::validate_text;

#[test]
fn unknown_variable_reports_name() {
    let err =
        validate_text("<?xml version=\"1.0\"?>\n<flex-config><bogus>true</bogus></flex-config>\n")
            .unwrap_err();
    assert_eq!(err.body, "unknown configuration variable 'bogus'");
    assert_eq!(err.line, Some(2));
}

#[test]
fn wrong_root_reports_expected() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<configuration><compiler><debug>true</debug></compiler></configuration>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "unexpected element 'configuration', expected 'flex-config'"
    );
    assert_eq!(err.line, Some(2));
}

#[test]
fn bad_bool_reports_true_false() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><debug>maybe</debug></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.debug' requires 'true' or 'false', got 'maybe'"
    );
}

#[test]
fn nested_element_under_single_arg_var_reports_element() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><debug>true</debug></compiler><load-config><filename>extra.xml</filename></load-config></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(err.body, "unexpected element 'filename'");
}

#[test]
fn bad_int_reports_integer() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><default-frame-rate>abc</default-frame-rate></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-frame-rate' requires an integer, got 'abc'"
    );
}

#[test]
fn bare_text_under_named_args_reports_count() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><default-size>100</default-size></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-size' expected 2 argument(s), got 0"
    );
}

#[test]
fn bare_text_under_theme_reports_cdata() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><theme>${flexlib}/themes/Spark/spark.css</theme></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(err.body, "unexpected CDATA");
}

#[test]
fn empty_file_reports_sax_end() {
    let err = validate_text("").unwrap_err();
    assert_eq!(err.line, None);
    assert!(
        err.body.contains("Premature end of file"),
        "got: {}",
        err.body
    );
}

#[test]
fn missing_source_path_reports_unable_to_open() {
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><source-path><path-element>nosuchdir</path-element></source-path></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(err.body, "unable to open 'nosuchdir'");
}

#[test]
fn valid_subset_passes() {
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><debug>true</debug></compiler><default-size><width>800</width><height>600</height></default-size><default-script-limits><max-recursion-depth>2000</max-recursion-depth><max-execution-time>120</max-execution-time></default-script-limits></flex-config>\n")
        .expect("valid subset must pass");
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><theme><filename>themes/Spark/spark.css</filename></compiler></flex-config>\n")
        .expect("theme with filename must pass");
}

#[test]
fn reference_line_renders_path_and_excerpt() {
    let err =
        validate_text("<?xml version=\"1.0\"?>\n<flex-config><bogus>true</bogus></flex-config>\n")
            .unwrap_err();
    assert_eq!(
        err.to_reference_line("/w/bad.xml"),
        "/w/bad.xml(2): Error: unknown configuration variable 'bogus'\n\n<flex-config><bogus>true</bogus></flex-config>\n"
    );
}

// Full-schema coverage. Each var/child below is a real Java config entry
// (`cfgXxx` setter or `getXxxConfiguration()` getter).

#[test]
fn full_schema_bool_var_is_validated() {
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><headless-server>maybe</headless-server></compiler></flex-config>\n").unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.headless-server' requires 'true' or 'false', got 'maybe'"
    );
}

#[test]
fn full_schema_child_config_and_single_string_are_accepted() {
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><fonts><advanced-anti-aliasing>false</advanced-anti-aliasing></fonts><actionscript-file-encoding>utf8</actionscript-file-encoding></compiler></flex-config>\n")
        .expect("schema child config and string var must pass");
}

// FLEX-309 audit pins: these two vars are NOT live in Java reflection
// (their cfg setters sit inside Java block comments;
// ConfigurationBuffer.isValidVar == false, probed against the bin-SDK
// mxmlc.jar). They remain accepted here via the disclosed baseline
// exceptions in tools/scrape_schema_exceptions.json so regeneration
// does not silently change the accepted surface. Removing them is
// a deliberate behavior change and must update these pins.
#[test]
fn baseline_exception_vars_are_accepted() {
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><local-fonts-snapshot>localFonts.ser</local-fonts-snapshot></compiler></flex-config>\n")
        .expect("baseline exception compiler.local-fonts-snapshot must pass");
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><generated-output>/tmp/gen</generated-output></flex-config>\n")
        .expect("baseline exception generated-output must pass");
    // Live analogue under compiler.fonts stays accepted too.
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><fonts><local-fonts-snapshot>localFonts.ser</local-fonts-snapshot></fonts></compiler></flex-config>\n")
        .expect("live compiler.fonts.local-fonts-snapshot must pass");
}

#[test]
fn long_type_mismatch_is_reported() {
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><benchmark-time-filter>abc</benchmark-time-filter></flex-config>\n").unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'benchmark-time-filter' requires a long, got 'abc'"
    );
}

#[test]
fn java_decode_accepts_hex_integer() {
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><default-background-color>0xFFFFFF</default-background-color></flex-config>\n")
        .expect("Integer.decode accepts 0x-prefixed hex");
}

#[test]
fn missing_named_argument_is_reported() {
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><default-size><width>800</width><foo>600</foo></default-size></flex-config>\n").unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-size' requires a value for 'height'"
    );
}

#[test]
fn duplicate_named_argument_is_reported() {
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><default-size><width>800</width><width>600</width></default-size></flex-config>\n").unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-size' expected 'height', got 'width'"
    );
}

#[test]
fn open_list_item_names_are_checked_before_path_resolution() {
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><source-path><bogus>nosuchdir</bogus></source-path></compiler></flex-config>\n").unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.source-path' expected 'path-element', got 'bogus'"
    );
}

#[test]
fn rsl_path_alternating_names_are_accepted() {
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><runtime-shared-library-path><path-element>a.swc</path-element><rsl-url>b.swf</rsl-url></runtime-shared-library-path></flex-config>\n")
        .expect("path-element/rsl-url is the Java getArgName sequence");
}

#[test]
fn hidden_schema_var_is_accepted() {
    // `file-specs` is hidden from `-dump-config` but `isValidVar` holds.
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><file-specs><path-element>Hello.as</path-element></file-specs></flex-config>\n")
        .expect("hidden Java vars are still valid config vars");
}

// ---------------------------------------------------------------------------
// FLEX-84: ConfigurationBuffer error fidelity. Each case below is synthetic
// and fails against the pre-port walker.

#[test]
fn alias_unaliases_before_var_lookup() {
    // `ConfigurationBuffer.unalias:1064` with `Configuration.getAliases:206`
    // (`l` -> `compiler.library-path`) and `:210`
    // (`keep` -> `compiler.keep-generated-actionscript`).
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><l><path-element>libs</path-element></l></flex-config>\n")
        .expect("root-level alias resolves via unalias");
    let err =
        validate_text("<?xml version=\"1.0\"?>\n<flex-config><keep>maybe</keep></flex-config>\n")
            .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'compiler.keep-generated-actionscript' requires 'true' or 'false', got 'maybe'"
    );
}

#[test]
fn nested_alias_is_not_a_root_alias() {
    // `ConfigurationBuffer.unalias:1064` is a single map lookup; `name()`
    // (`FileConfigurator.java:320-326`) builds `compiler.l`, which is not a key.
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><compiler><l><path-element>x</path-element></l></compiler></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(err.body, "unknown configuration variable 'compiler.l'");
}

#[test]
fn wrong_item_name_is_missing_argument_before_count_check() {
    // `FileConfigurator.setVar:435-448` (MissingArgument) precedes
    // `ConfigurationBuffer.setVar:144-151` (IncorrectArgumentCount).
    let err = validate_text(
        "<?xml version=\"1.0\"?>\n<flex-config><default-size><foo>800</foo></default-size></flex-config>\n",
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-size' requires a value for 'width'"
    );
}

#[test]
fn duplicate_names_disable_by_name_before_count_check() {
    // `FileConfigurator.setVar:414-432`: a duplicate item name clears
    // `byName`; `:450-464` then checks names positionally, reusing the last
    // `ConfigurationInfo.getArgName:113-115` for index 2.
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><default-size><width>800</width><height>600</height><width>700</width></default-size></flex-config>\n").unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-size' expected 'height', got 'width'"
    );
}

#[test]
fn bad_append_value_reports_bad_append_value() {
    // `FileConfigurator.startElement:256-272`; message from
    // `ConfigurationException_en.properties:40`.
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><debug append=\"yes\">true</debug></compiler></flex-config>\n").unwrap_err();
    assert_eq!(err.body, "'append' value must be 'true' or 'false'");
    assert_eq!(err.line, Some(2));
    validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><debug append=\"TRUE\">true</debug></compiler></flex-config>\n")
        .expect("Boolean.valueOf is case-insensitive");
}

#[test]
fn stray_text_before_child_reports_child_line() {
    // `FileConfigurator.startElement:220-225`: locator points at the newly
    // opened element, not the enclosing container.
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler>\n  stray\n  <debug>true</debug>\n</compiler></flex-config>\n").unwrap_err();
    assert_eq!(err.body, "unexpected CDATA");
    assert_eq!(err.line, Some(4));
}

#[test]
fn source_path_locale_token_expands_before_path_check() {
    // `CompilerConfiguration.cfgSourcePath:1989,1996` ->
    // `expandLocaleToken:263-303`: `nosuch/{locale}` becomes `nosuch/en_US`
    // (the hermetic default locale) before `checkNewSourcePathElements`.
    let err = validate_text("<?xml version=\"1.0\"?>\n<flex-config><compiler><source-path><path-element>nosuch/{locale}</path-element></source-path></compiler></flex-config>\n").unwrap_err();
    assert_eq!(err.body, "unable to open 'nosuch/en_US'");
}

#[test]
fn token_expanded_numeric_value_is_validated_after_substitution() {
    use flex_config::{TokenContext, strict::validate_file};

    let ok = TokenContext::new("/sdk/frameworks", "flex")
        .with_custom_tokens(vec![("rate".to_string(), "30".to_string())]);
    validate_file(
        "<?xml version=\"1.0\"?>\n<flex-config><default-frame-rate>${rate}</default-frame-rate></flex-config>\n",
        None,
        &ok,
    )
    .expect("the token expands to a valid integer before type checking");

    let bad = TokenContext::new("/sdk/frameworks", "flex")
        .with_custom_tokens(vec![("rate".to_string(), "abc".to_string())]);
    let err = validate_file(
        "<?xml version=\"1.0\"?>\n<flex-config><default-frame-rate>${rate}</default-frame-rate></flex-config>\n",
        None,
        &bad,
    )
    .unwrap_err();
    assert_eq!(
        err.body,
        "configuration variable 'default-frame-rate' requires an integer, got 'abc'"
    );
}

#[test]
fn token_expanded_source_path_resolves_beside_config_file() {
    use flex_config::{TokenContext, strict::validate_file};

    let root = std::env::temp_dir().join("flex-config-token-path-test");
    let cfg = root.join("cfg");
    let src = cfg.join("src");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&src).expect("fixture dir");
    let ctx = TokenContext::new("/sdk/frameworks", "flex")
        .with_custom_tokens(vec![("base".to_string(), "src".to_string())]);
    let xml = "<?xml version=\"1.0\"?>\n<flex-config><compiler><source-path><path-element>${base}</path-element></source-path></compiler></flex-config>\n";
    validate_file(xml, Some(&cfg), &ctx).expect("cfg/src exists, cwd/src does not");
    // A different token value must be resolved beside cfg too, not in cwd.
    let missing = TokenContext::new("/sdk/frameworks", "flex")
        .with_custom_tokens(vec![("base".to_string(), "absent".to_string())]);
    let err = validate_file(xml, Some(&cfg), &missing).unwrap_err();
    assert!(
        err.body.contains("unable to open 'absent'"),
        "unexpected: {}",
        err.body
    );
    let _ = std::fs::remove_dir_all(&root);
}
