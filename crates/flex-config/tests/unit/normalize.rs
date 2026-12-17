//! Java argv normalization runtime (FLEX-152 slice 2): token
//! rewriting, `AmbiguousParse` verdicts, and `split_multi` — the
//! generic machinery the `FlexConfig` derive generates against
//! (it lives here because a proc-macro crate cannot export
//! runtime items; see `src/group.rs`).

use flex_config::normalize::{
    ambiguous_list_var, normalize_java_flags, scan_locale_occurrences, split_multi,
};

fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn single_dash_longs_rewritten() {
    assert_eq!(
        normalize_java_flags(&argv(&["-output=x.swf"])),
        vec!["--output=x.swf".to_string()]
    );
    assert_eq!(
        normalize_java_flags(&argv(&["-compiler.debug"])),
        vec!["--compiler.debug".to_string()]
    );
    assert_eq!(
        normalize_java_flags(&argv(&["-source-path", "a"])),
        vec!["--source-path".to_string(), "a".to_string()]
    );
    // Shorts stay shorts; two-dash spellings pass through.
    assert_eq!(
        normalize_java_flags(&argv(&["-o", "x.swf", "--debug"])),
        vec!["-o".to_string(), "x.swf".to_string(), "--debug".to_string()]
    );
}

#[test]
fn append_markers_stripped() {
    assert_eq!(
        normalize_java_flags(&argv(&["-load-config+=a.xml"])),
        vec!["--load-config=a.xml".to_string()]
    );
    assert_eq!(
        normalize_java_flags(&argv(&["-l+=libs"])),
        vec!["-l=libs".to_string()]
    );
    // Double-dash append spelling (Java accepts either dash form).
    assert_eq!(
        normalize_java_flags(&argv(&["--locale+=ja_JP"])),
        vec!["--locale=ja_JP".to_string()]
    );
}

#[test]
fn scan_locale_occurrences_preserves_order_and_append() {
    use flex_config::LocaleOccurrence as Occ;
    let found = scan_locale_occurrences(&argv(&[
        "-locale=fr_FR,de_DE",
        "--compiler.locale+=ja_JP",
        "-locale",
        "es_ES",
        "--locale=",
        "-output=x.swf",
        "--",
        "-locale=ko_KR",
    ]));
    assert_eq!(
        found,
        vec![
            Occ::plain(vec!["fr_FR".to_string(), "de_DE".to_string()]),
            Occ::appended(vec!["ja_JP".to_string()]),
            Occ::plain(vec!["es_ES".to_string()]),
            Occ::plain(vec![]),
        ]
    );
    // Bare flag (next token is another option) -> empty occurrence.
    assert_eq!(
        scan_locale_occurrences(&argv(&["-locale", "-output=x.swf"])),
        vec![Occ::plain(vec![])]
    );
    // `+token` space form consumes its value; unrelated flags ignored.
    assert_eq!(
        scan_locale_occurrences(&argv(&["+flexlib", "/sdk", "-output=x.swf"])),
        vec![]
    );
    assert_eq!(scan_locale_occurrences(&argv(&[])), vec![]);
}

#[test]
fn has_configname_token_spellings() {
    use flex_config::normalize::has_configname_token;
    for yes in [
        "+configname=air",
        "++configname=air",
        "+configname",
        "-configname=air",
        "--configname",
        "--configname=airmobile",
    ] {
        assert!(has_configname_token(&argv(&[yes])), "{yes} must count");
    }
    for no in [
        "Main.mxml",
        "configname",
        "-output=x",
        "+confignamex=1",
        "-compiler.x=1",
    ] {
        assert!(!has_configname_token(&argv(&[no])), "{no} must not count");
    }
    // After `--` everything is a file spec.
    assert!(!has_configname_token(&argv(&["--", "+configname=air"])));
    assert!(has_configname_token(&argv(&["+configname=air", "--"])));
}

#[test]
fn plus_tokens_map_to_long_flags() {
    assert_eq!(
        normalize_java_flags(&argv(&["+flexlib=/opt/fx"])),
        vec!["--flexlib=/opt/fx".to_string()]
    );
    assert_eq!(
        normalize_java_flags(&argv(&["+configname=air"])),
        vec!["--configname=air".to_string()]
    );
    // Unknown `+tokens` are the driver's custom-token pre-scan,
    // not normalize's business: they pass through untouched.
    assert_eq!(
        normalize_java_flags(&argv(&["+custom=1"])),
        vec!["+custom=1".to_string()]
    );
}

#[test]
fn ambiguous_parse_triggers() {
    let cases: Vec<(&[&str], Option<&str>)> = vec![
        (
            &["-compiler.locale", "en_US", "Hello.as"],
            Some("compiler.locale"),
        ),
        (&["--locale", "en_US", "Hello.as"], Some("compiler.locale")),
        (&["--source-path", "a", "b"], Some("compiler.source-path")),
        (&["--locale=en_US", "Hello.as"], None),
        (&["--locale", "en_US", "--debug", "Hello.as"], None),
        (&["--locale", "en_US", "--", "Hello.as"], None),
        (&["--", "--locale", "a", "b"], None),
        (&["--includes", "a", "b", "c"], Some("includes")),
    ];
    for (raw, want) in cases {
        let normalized = normalize_java_flags(&argv(raw));
        assert_eq!(ambiguous_list_var(&normalized), want, "for {raw:?}");
    }
}

#[test]
fn dotted_single_and_double_dash_agree() {
    // FLEX-161: `-compiler.x` and `--compiler.x` normalize to the
    // same token (Java `CommandLineConfigurator.java:143` treats
    // one/two dashes alike); the derive's clap alias then resolves
    // leaf and dotted spellings onto one field. The leaf
    // `library-path` token (a real mxmlc alias since FLEX-161)
    // keeps its `LIST_VARS` ambiguity verdict.
    for dotted in ["compiler.debug", "compiler.source-path", "compiler.locale"] {
        let single = format!("-{dotted}");
        let double = format!("--{dotted}");
        assert_eq!(
            normalize_java_flags(&argv(&[&single])),
            normalize_java_flags(&argv(&[&double])),
            "{dotted}"
        );
    }
    assert_eq!(
        ambiguous_list_var(&normalize_java_flags(&argv(&["-library-path", "a", "b"]))),
        Some("compiler.library-path")
    );
}

#[test]
fn split_multi_cases() {
    let cases: Vec<(Vec<&str>, Option<Vec<&str>>)> = vec![
        (vec![], None),
        (vec![""], Some(vec![])),
        (vec!["a"], Some(vec!["a"])),
        (vec!["a,b", "c"], Some(vec!["a", "b", "c"])),
        (vec![" a , ", ",b"], Some(vec!["a", "b"])),
    ];
    for (raw, want) in cases {
        let values = argv(&raw);
        let want_owned: Option<Vec<String>> = want.map(|pieces| {
            pieces
                .iter()
                .map(std::string::ToString::to_string)
                .collect()
        });
        assert_eq!(split_multi(&values), want_owned, "for {values:?}");
    }
}
