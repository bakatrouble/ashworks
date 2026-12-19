//! Alias-pair collapse matrix (FLEX-161): every collapsed
//! variable parses identically via each spelling (`-compiler.x`,
//! `--compiler.x`, `-x`, `--x`); dual *single-set* spellings reject
//! (Java `IllegalMultipleSet`, `ConfigurationBuffer.java:304-307`;
//! probes P1/P12/P13b/P20/P22/P23/P30-P32 in
//! `docs/workflow/config-crate.md`); dual *list* spellings append
//! in argv order (Java `allowMultiple`, probes P5/P6/P16/P17).
//! Held spellings (`-l` folding, `-sp`/`-el`, deep-dotted leaves)
//! keep their slice-3a behavior, pinned below.

use flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

fn parse_ok(raw: &[&str]) -> MxmlcArgs {
    MxmlcArgs::parse_compat(&argv(raw))
        .unwrap_or_else(|e| panic!("expected accept for {raw:?}, got: {}", e.render()))
}

fn parse_err(raw: &[&str]) {
    assert!(
        MxmlcArgs::parse_compat(&argv(raw)).is_err(),
        "expected rejection for {raw:?}"
    );
}

/// Single-set bool pairs: each spelling alone sets the one field;
/// any two occurrences (mixed or repeated) reject.
#[test]
fn bool_pairs_equivalent_and_dual_rejects() {
    // (leaf, dotted, accessor probe via group equality below)
    let pairs: &[(&str, &str)] = &[
        ("debug", "compiler.debug"),
        ("optimize", "compiler.optimize"),
        ("strict", "compiler.strict"),
        ("accessible", "compiler.accessible"),
        (
            "show-actionscript-warnings",
            "compiler.show-actionscript-warnings",
        ),
        ("show-binding-warnings", "compiler.show-binding-warnings"),
        (
            "show-deprecation-warnings",
            "compiler.show-deprecation-warnings",
        ),
        ("omit-trace-statements", "compiler.omit-trace-statements"),
        ("as3", "compiler.as3"),
        ("es", "compiler.es"),
    ];
    for (leaf, dotted) in pairs {
        for form in [
            format!("-{leaf}=false"),
            format!("--{leaf}=false"),
            format!("-{dotted}=false"),
            format!("--{dotted}=false"),
        ] {
            let parsed = parse_ok(&[form.as_str(), "Main.mxml"]);
            assert_eq!(parsed.file_specs, vec!["Main.mxml"], "{form}");
        }
        // Leaf and dotted single forms land on the same field.
        let via_leaf = parse_ok(&[&format!("-{leaf}=false"), "Main.mxml"]);
        let via_dotted = parse_ok(&[&format!("-{dotted}=false"), "Main.mxml"]);
        assert_eq!(via_leaf.compiler, via_dotted.compiler, "{leaf}/{dotted}");
        // Mixed dual + repeated dual reject.
        parse_err(&[
            &format!("-{leaf}=false"),
            &format!("-{dotted}=true"),
            "Main.mxml",
        ]);
        parse_err(&[
            &format!("-{dotted}=true"),
            &format!("-{dotted}=false"),
            "Main.mxml",
        ]);
    }
}

/// Keep-generated triple: dotted long, leaf long, explicit `-keep`.
#[test]
fn keep_generated_triple() {
    for form in [
        "-compiler.keep-generated-actionscript=false",
        "--compiler.keep-generated-actionscript=false",
        "-keep-generated-actionscript=false",
        "--keep-generated-actionscript=false",
        "-keep=false",
        "--keep=false",
        "-keep",
    ] {
        let parsed = parse_ok(&[form, "Main.mxml"]);
        assert_eq!(parsed.file_specs, vec!["Main.mxml"], "{form}");
    }
    let via_keep = parse_ok(&["-keep=false", "Main.mxml"]);
    let via_dotted = parse_ok(&["-compiler.keep-generated-actionscript=false", "Main.mxml"]);
    assert_eq!(via_keep.compiler, via_dotted.compiler);
    assert_eq!(via_keep.compiler.keep_generated_value(), Some(false));
    // Any pair rejects (probe P12).
    parse_err(&[
        "-keep",
        "-compiler.keep-generated-actionscript=true",
        "Main.mxml",
    ]);
    parse_err(&[
        "-keep=false",
        "-keep-generated-actionscript=true",
        "Main.mxml",
    ]);
    parse_err(&["-keep", "-keep", "Main.mxml"]);
}

/// List pairs: both spellings append in argv order (interleaved
/// included); former main-first/short-wins merges are gone.
#[test]
fn list_pairs_append_argv_order() {
    let parsed = parse_ok(&[
        "-compiler.source-path=a",
        "-source-path=b",
        "-compiler.source-path=c",
        "Main.mxml",
    ]);
    assert_eq!(parsed.paths.source_path_values(), vec!["a", "b", "c"]);

    let parsed = parse_ok(&[
        "--compiler.locale=ja_JP",
        "--locale=en_US,fr_FR",
        "-compiler.locale=de_DE",
        "Main.mxml",
    ]);
    assert_eq!(
        parsed.paths.locale_values(),
        Some(vec![
            "ja_JP".to_string(),
            "en_US".to_string(),
            "fr_FR".to_string(),
            "de_DE".to_string()
        ])
    );

    let parsed = parse_ok(&[
        "-compiler.namespaces.namespace=u1,m1",
        "-namespace=u2,m2",
        "Main.mxml",
    ]);
    assert_eq!(parsed.paths.namespace, vec!["u1,m1", "u2,m2"]);

    let parsed = parse_ok(&["--compiler.define=NS::y,2", "--define=NS::x,1", "Main.mxml"]);
    assert_eq!(parsed.compiler.define_values(), vec!["NS::y,2", "NS::x,1"]);
}

/// Leaf/dotted completions on fields that keep one spelling today
/// (compiler.library-path leaf, external leaf, keep-as3 leaf,
/// theme dotted): single forms agree; lists append.
#[test]
fn leaf_and_dotted_completions() {
    let parsed = parse_ok(&["-library-path=libs", "Main.mxml"]);
    assert_eq!(parsed.paths.compiler_library_path, vec!["libs"]);
    let parsed = parse_ok(&["-compiler.library-path=a", "-library-path=b", "Main.mxml"]);
    assert_eq!(parsed.paths.compiler_library_path, vec!["a", "b"]);

    let parsed = parse_ok(&["-external-library-path=ext", "Main.mxml"]);
    assert_eq!(parsed.paths.compiler_external_library_path, vec!["ext"]);

    let parsed = parse_ok(&["-keep-as3-metadata=A", "Main.mxml"]);
    assert_eq!(
        parsed.compiler.compiler_keep_as3_metadata,
        vec!["A".to_string()]
    );

    let parsed = parse_ok(&["-compiler.theme=t.css", "-theme=u.css", "Main.mxml"]);
    assert_eq!(parsed.paths.theme, vec!["t.css", "u.css"]);

    // `+=` append forms normalize onto the same fields.
    let parsed = parse_ok(&["-define+=NS::x,1", "-source-path+=src", "Main.mxml"]);
    assert_eq!(parsed.compiler.define_values(), vec!["NS::x,1"]);
    assert_eq!(parsed.paths.source_path_values(), vec!["src"]);
}

/// Held spellings keep slice-3a behavior (FLEX-161 held pairs):
/// `-l` records into its own unread field; explicit `-sp`/`-el`
/// and deep-dotted leaves (`-flash-type`, `-services`) still
/// reject. Unknown spellings reject unchanged.
#[test]
fn held_spellings_unchanged() {
    let parsed = parse_ok(&["-l", "shortlibs", "Main.mxml"]);
    assert_eq!(parsed.paths.l_alias, vec!["shortlibs"]);
    assert!(parsed.paths.compiler_library_path.is_empty());

    parse_err(&["-sp=src", "Main.mxml"]);
    parse_err(&["-el=ext", "Main.mxml"]);
    parse_err(&["-flash-type=center", "Main.mxml"]);
    parse_err(&["-services=svc.xml", "Main.mxml"]);
    parse_err(&["--nope=1", "Main.mxml"]);
}
