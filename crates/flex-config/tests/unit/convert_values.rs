//! Flat-TOML -> `flex.toml` value pins (FLEX-162): typed
//! conversions, alias-resolution warnings, uncovered warn-and-omit,
//! target attachment, and malformed-value hard errors.

use flex_config::convert::flat_to_project;

use super::convert::{arr, b, convert, doc, get, meta, s};

#[test]
fn typed_conversions() {
    let converted = convert(
        r#"
        swf-version = "0x11"
        default-background-color = "0x112233"
        default-frame-rate = "24"
        default-size = ["800,600"]
        default-script-limits = ["1000", "60"]
        jobs = "auto"
        "frames.frame" = ["extra,Foo,Bar"]
        namespace = ["http://example.com/mx,manifests.xml"]
        runtime-shared-library-path = ["a.swc,http://x/a.swf"]
        "#,
    );
    assert!(
        converted.warnings.is_empty(),
        "warnings: {:?}",
        converted.warnings
    );
    let compiler = get(&converted.value, "compiler");
    assert_eq!(get(compiler, "swf-version"), &toml::Value::Integer(17));
    assert_eq!(
        get(compiler, "default-background-color"),
        &toml::Value::Integer(0x11_2233)
    );
    assert_eq!(
        get(compiler, "default-frame-rate"),
        &toml::Value::Integer(24)
    );
    assert_eq!(
        get(compiler, "default-size"),
        &toml::Value::Array(vec![toml::Value::Integer(800), toml::Value::Integer(600)])
    );
    assert_eq!(
        get(compiler, "default-script-limits"),
        &toml::Value::Array(vec![toml::Value::Integer(1000), toml::Value::Integer(60)])
    );
    assert_eq!(get(compiler, "jobs"), &s("auto"));
    let Some(frames) = get(compiler, "frames").as_array() else {
        panic!("frames array");
    };
    assert_eq!(frames.len(), 1);
    assert_eq!(get(&frames[0], "label"), &s("extra"));
    assert_eq!(get(&frames[0], "classes"), &arr(&["Foo", "Bar"]));
    assert_eq!(
        get(compiler, "namespace"),
        &arr(&["http://example.com/mx,manifests.xml"])
    );
}

#[test]
fn alias_conflict_warns_equal_dedupes_silently() {
    let converted = convert("debug = true\n\"compiler.debug\" = false\n");
    assert_eq!(get(get(&converted.value, "compiler"), "debug"), &b(true));
    assert_eq!(converted.warnings.len(), 1);
    assert!(
        converted.warnings[0].contains(
            "configuration variable 'compiler.debug' was set via multiple spellings \
             ('debug', 'compiler.debug'); the 'debug' value was kept"
        ),
        "warning: {}",
        converted.warnings[0]
    );
    let equal = convert("debug = true\n\"compiler.debug\" = true\n");
    assert!(equal.warnings.is_empty(), "warnings: {:?}", equal.warnings);
}

#[test]
fn locale_short_spelling_wins_with_warning() {
    let converted = convert("locale = [\"en_US\"]\n\"compiler.locale\" = [\"ja_JP\"]\n");
    assert_eq!(
        get(get(&converted.value, "compiler"), "locale"),
        &arr(&["en_US"])
    );
    assert_eq!(converted.warnings.len(), 1);
    assert!(
        converted.warnings[0].contains("configuration variable 'compiler.locale' was set via both"),
        "warning: {}",
        converted.warnings[0]
    );
}

#[test]
fn uncovered_warns_once_per_canonical_defaults_noise_silent() {
    let converted = convert(
        r#"
        version = false
        help = []
        as3 = true
        configname = "air"
        diagnostics-format = "json"
        "compiler.omit-trace-statements" = true
        omit-trace-statements = false
        "compiler.services" = ["svc.xml"]
        mystery-key = 1
        "#,
    );
    assert_eq!(converted.value, toml::Value::Table(toml::Table::new()));
    let joined = converted.warnings.join("\n");
    for var in [
        "'compiler.as3'",
        "'configname'",
        "'diagnostics-format'",
        "'compiler.omit-trace-statements'",
        "'compiler.services'",
        "'mystery-key'",
    ] {
        assert!(joined.contains(var), "missing {var} in:\n{joined}");
        assert!(joined.contains("is not representable in flex.toml and was omitted"));
    }
    // One warning per canonical, however many spellings set it.
    assert_eq!(converted.warnings.len(), 6, "warnings:\n{joined}");
}

#[test]
fn l_alias_omitted_because_recorded_but_unread() {
    let converted = convert("\"compiler.library-path\" = [\"libs\"]\nl = [\"secret\"]\n");
    assert_eq!(
        get(get(&converted.value, "compiler"), "library-path"),
        &arr(&["libs"])
    );
    assert_eq!(converted.warnings.len(), 1);
    assert!(
        converted.warnings[0].contains("via '-l' is recorded but unread and was omitted"),
        "warning: {}",
        converted.warnings[0]
    );
}

#[test]
fn output_and_file_spec_target_attachment() {
    let no_target = convert("output = \"out.swf\"\n");
    assert_eq!(no_target.value, toml::Value::Table(toml::Table::new()));
    assert!(no_target.warnings[0].contains("'output' has no [[target]] to attach to"));

    let multi = convert("\"file-spec\" = [\"A.mxml\", \"B.mxml\"]\noutput = \"out.swf\"\n");
    assert_eq!(multi.value, toml::Value::Table(toml::Table::new()));
    let joined = multi.warnings.join("\n");
    assert!(
        joined.contains("'file-spec' with 2 entries is not representable"),
        "{joined}"
    );
    assert!(joined.contains("'output' has no [[target]]"), "{joined}");

    let empty_specs = convert("\"file-spec\" = []\n");
    assert!(
        empty_specs.warnings.is_empty(),
        "warnings: {:?}",
        empty_specs.warnings
    );
}

#[test]
fn malformed_values_are_hard_errors() {
    let cases: &[(&str, &str)] = &[
        (
            "debug = \"yes\"\n",
            "configuration variable 'compiler.debug' requires 'true' or 'false', got 'yes'",
        ),
        (
            "swf-version = \"abc\"\n",
            "configuration variable 'swf-version' requires an integer, got 'abc'",
        ),
        (
            "swf-version = \"-1\"\n",
            "configuration variable 'swf-version' requires an integer, got '-1'",
        ),
        (
            "default-size = [\"800\"]\n",
            "configuration variable 'default-size' must name exactly two integers",
        ),
        (
            "default-size = [\"a\", \"b\"]\n",
            "configuration variable 'default-size' requires an integer, got 'a'",
        ),
        (
            "\"frames.frame\" = [\"onlylabel\"]\n",
            "expected at least 2 argument(s) (label, classname...), got 1",
        ),
        (
            "\"frames.frame\" = [\"bad label,Foo\"]\n",
            "label 'bad label' must be non-empty without commas or whitespace",
        ),
        (
            "\"compiler.define\" = [\"nocomma\"]\n",
            "configuration variable 'compiler.define' requires non-empty name and value",
        ),
        (
            "source-path = \"src\"\n",
            "configuration variable 'compiler.source-path' requires a list of strings",
        ),
        (
            "locale = [\"\"]\n",
            "configuration variable 'compiler.locale' entries must not be empty",
        ),
        (
            "namespace = [\"nocomma\"]\n",
            "configuration variable 'compiler.namespaces.namespace' requires non-empty uri and manifest",
        ),
        (
            "runtime-shared-library-path = [\"onlyone\"]\n",
            "requires 'swc,rsl-url[,failover]'",
        ),
    ];
    for (text, needle) in cases {
        let error = flat_to_project(&doc(text), &meta()).expect_err("malformed must fail");
        assert!(
            error.message().contains(needle),
            "case {text:?}: expected {needle:?} in {:?}",
            error.message()
        );
    }
    let error = flat_to_project(&toml::Value::String("x".to_string()), &meta())
        .expect_err("non-table must fail");
    assert!(
        error.message().contains("must be a table"),
        "{}",
        error.message()
    );
}
