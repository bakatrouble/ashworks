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
