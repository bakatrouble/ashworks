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
// (`cfgXxx` setter or `getXxxConfiguration()` getter) not pinned by the
// original corpus table.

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
