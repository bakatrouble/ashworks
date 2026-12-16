//! `flex.toml` -> flat TOML conversion and both round-trips
//! (FLEX-162): preferred flat spellings, target folding, lossy
//! pins, reverse warnings/errors.

use flex_config::convert::{flat_to_project, project_to_flat};

use super::convert::{arr, b, doc, get, meta, s};

fn to_flat(text: &str) -> flex_config::convert::ConvertedDocument {
    project_to_flat(&doc(text), &meta()).unwrap_or_else(|e| panic!("conversion succeeds: {e}"))
}

/// Assert flat `key = expected` for each case (value equality).
fn check(flat: &toml::Value, cases: &[(&str, toml::Value)]) {
    for (key, expected) in cases {
        assert_eq!(get(flat, key), expected, "flat key {key}");
    }
}

#[test]
fn project_to_flat_preferred_spellings() {
    let converted = to_flat(
        r#"
        [project]
        flexlib = "/opt/fx"
        [compiler]
        source-path = ["src"]
        library-path = ["libs"]
        external-library-path = ["ext"]
        include-libraries = ["must.swc"]
        locale = ["en_US"]
        theme = ["theme.css"]
        namespace = ["http://x,manifests.xml"]
        defines = ["CONFIG::debug,false"]
        keep-as3-metadata = ["Bindable"]
        externs = ["Ex"]
        includes = ["Inc"]
        runtime-shared-library-path = ["a.swc,http://x/a.swf"]
        runtime-shared-libraries = ["http://x/b.swf"]
        target-player = "27.0"
        swf-version = 17
        debug = true
        optimize = false
        warnings = true
        use-network = false
        static-link-runtime-shared-libraries = false
        default-size = [800, 600]
        default-background-color = 1122867
        default-frame-rate = 24
        default-script-limits = [1000, 60]
        jobs = 4
        frames = [{ label = "extra", classes = ["Foo", "Bar"] }]
        "#,
    );
    assert!(
        converted.warnings.is_empty(),
        "warnings: {:?}",
        converted.warnings
    );
    let flat = &converted.value;
    check(
        flat,
        &[
            ("flexlib", s("/opt/fx")),
            ("source-path", arr(&["src"])),
            ("compiler.library-path", arr(&["libs"])),
            ("compiler.external-library-path", arr(&["ext"])),
            ("compiler.include-libraries", arr(&["must.swc"])),
            ("compiler.define", arr(&["CONFIG::debug,false"])),
            ("compiler.keep-as3-metadata", arr(&["Bindable"])),
            ("namespace", arr(&["http://x,manifests.xml"])),
            ("locale", arr(&["en_US"])),
            ("theme", arr(&["theme.css"])),
            ("externs", arr(&["Ex"])),
            ("includes", arr(&["Inc"])),
            (
                "runtime-shared-library-path",
                arr(&["a.swc,http://x/a.swf"]),
            ),
            ("runtime-shared-libraries", arr(&["http://x/b.swf"])),
            ("target-player", s("27.0")),
            ("swf-version", s("17")),
            ("debug", b(true)),
            ("optimize", b(false)),
            ("warnings", b(true)),
            ("use-network", b(false)),
            ("static-link-runtime-shared-libraries", b(false)),
            ("default-size", arr(&["800", "600"])),
            ("default-background-color", s("1122867")),
            ("default-frame-rate", s("24")),
            ("default-script-limits", arr(&["1000", "60"])),
            ("jobs", s("4")),
            ("frames.frame", arr(&["extra,Foo,Bar"])),
        ],
    );
    // Project-only shapes stay out of the flat document.
    let table = flat.as_table().unwrap_or_else(|| panic!("flat table"));
    for absent in ["defines", "frames", "library-path", "l"] {
        assert!(!table.contains_key(absent), "unexpected flat key {absent}");
    }
}

#[test]
fn project_target_folds_over_compiler() {
    let converted = to_flat(
        r#"
        [compiler]
        source-path = ["a"]
        debug = true
        locale = ["en_US"]
        [[target]]
        name = "app"
        kind = "application"
        main = "Main.mxml"
        output = "out.swf"
        [target.compiler]
        source-path = ["b"]
        debug = false
        "#,
    );
    check(
        &converted.value,
        &[
            ("file-spec", arr(&["Main.mxml"])),
            ("output", s("out.swf")),
            ("source-path", arr(&["a", "b"])),
            ("debug", b(false)),
            ("locale", arr(&["en_US"])),
        ],
    );
    // `name` warns; `kind = "application"` is the default and silent.
    assert_eq!(
        converted.warnings.len(),
        1,
        "warnings: {:?}",
        converted.warnings
    );
    assert!(converted.warnings[0].contains("unsupported configuration variable 'target.name'"));
}

#[test]
fn reverse_warnings_pin_unrepresentable_shapes() {
    let converted = to_flat(
        r#"
        [project]
        name = "demo"
        flexlib = "/opt/fx"
        [compiler]
        debug = true
        bogus-key = 1
        [mystery]
        x = 1
        [[target]]
        main = "A.mxml"
        kind = "library"
        [[target]]
        main = "B.mxml"
        "#,
    );
    let joined = converted.warnings.join("\n");
    for needle in [
        "unsupported configuration variable 'project.name'",
        "unsupported configuration variable 'bogus-key'",
        "unsupported configuration variable 'mystery'",
        "'target' with 2 entries is not representable in flat TOML; targets beyond the first were omitted",
        "unsupported configuration variable 'target.kind' with value 'library'",
    ] {
        assert!(joined.contains(needle), "missing {needle} in:\n{joined}");
    }
    // The first target still converts.
    check(&converted.value, &[("file-spec", arr(&["A.mxml"]))]);
}

#[test]
fn reverse_malformed_values_are_hard_errors() {
    let cases: &[(&str, &str)] = &[
        (
            "[compiler]\ndebug = 1\n",
            "requires 'true' or 'false', got '1'",
        ),
        (
            "[compiler]\nswf-version = \"abc\"\n",
            "configuration variable 'swf-version' requires an integer, got 'abc'",
        ),
        (
            "[compiler]\ndefault-size = [800]\n",
            "configuration variable 'default-size' must be [width, height]",
        ),
        (
            "[compiler]\nframes = [{ label = \"x\", classes = [] }]\n",
            "entry 'x' must name at least one class",
        ),
        (
            "[compiler]\nsource-path = \"a\"\n",
            "requires a list of strings",
        ),
        (
            "[[target]]\noutput = \"o.swf\"\n",
            "configuration variable 'target.main' requires a value, got ''",
        ),
        (
            "[[target]]\nmain = \"A.mxml\"\nkind = \"widget\"\n",
            "configuration variable 'target.kind' requires 'application' or 'library'",
        ),
    ];
    for (text, needle) in cases {
        let error = project_to_flat(&doc(text), &meta()).expect_err("malformed must fail");
        assert!(
            error.message().contains(needle),
            "case {text:?}: expected {needle:?} in {:?}",
            error.message()
        );
    }
}

#[test]
fn roundtrip_flat_project_flat_normalizes_spellings_only() {
    let flat_text = r#"
        flexlib = "/opt/fx"
        output = "out.swf"
        "file-spec" = ["Main.mxml"]
        target-player = "27.0"
        swf-version = "17"
        source-path = ["src"]
        "compiler.library-path" = ["libs"]
        locale = ["en_US"]
        debug = true
        "compiler.define" = ["CONFIG::debug,false"]
        "compiler.keep-as3-metadata" = ["Bindable"]
        default-size = ["800", "600"]
        default-background-color = "0x112233"
        "frames.frame" = ["extra,Foo,Bar"]
        "#;
    let project =
        flat_to_project(&doc(flat_text), &meta()).unwrap_or_else(|e| panic!("forward: {e}"));
    assert!(
        project.warnings.is_empty(),
        "forward warnings: {:?}",
        project.warnings
    );
    let back = to_flat_value(&project.value);
    check(
        &back,
        &[
            ("flexlib", s("/opt/fx")),
            ("output", s("out.swf")),
            ("file-spec", arr(&["Main.mxml"])),
            ("target-player", s("27.0")),
            ("swf-version", s("17")),
            ("source-path", arr(&["src"])),
            ("compiler.library-path", arr(&["libs"])),
            ("compiler.define", arr(&["CONFIG::debug,false"])),
            ("compiler.keep-as3-metadata", arr(&["Bindable"])),
            ("locale", arr(&["en_US"])),
            ("debug", b(true)),
            ("default-size", arr(&["800", "600"])),
            ("frames.frame", arr(&["extra,Foo,Bar"])),
        ],
    );
    // Lossy pin: the hex color spelling normalizes to decimal.
    check(&back, &[("default-background-color", s("1122867"))]);
}

fn to_flat_value(project: &toml::Value) -> toml::Value {
    let converted = project_to_flat(project, &meta()).unwrap_or_else(|e| panic!("reverse: {e}"));
    assert!(
        converted.warnings.is_empty(),
        "reverse warnings: {:?}",
        converted.warnings
    );
    converted.value
}

#[test]
fn roundtrip_project_flat_project_is_exact_on_defaults_only() {
    let project_text = r#"
        [project]
        flexlib = "/opt/fx"
        [compiler]
        source-path = ["src"]
        library-path = ["libs"]
        locale = ["en_US"]
        target-player = "27.0"
        swf-version = 17
        debug = true
        warnings = false
        defines = ["CONFIG::debug,false"]
        keep-as3-metadata = ["Bindable"]
        default-size = [800, 600]
        default-background-color = 1122867
        default-frame-rate = 24
        default-script-limits = [1000, 60]
        jobs = "auto"
        frames = [{ label = "extra", classes = ["Foo", "Bar"] }]
        "#;
    let flat = to_flat(project_text);
    assert!(
        flat.warnings.is_empty(),
        "reverse warnings: {:?}",
        flat.warnings
    );
    let back = flat_to_project(&flat.value, &meta()).unwrap_or_else(|e| panic!("forward: {e}"));
    assert!(
        back.warnings.is_empty(),
        "forward warnings: {:?}",
        back.warnings
    );
    assert_eq!(back.value, doc(project_text));
}
