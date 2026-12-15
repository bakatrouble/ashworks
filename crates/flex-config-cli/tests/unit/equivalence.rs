//! Equivalence guardrail harness: parse the same raw argv through
//! the current `mxmlc-cli` `Args` (normalize + `try_parse_from`, with
//! the driver's `load-config+=` probe) and through the unified
//! definition, requiring identical mapped values or identical
//! rejection. Normalization and `AmbiguousParse` detection must agree
//! token-for-token / verdict-for-verdict.

use clap::Parser as _;
use flex_config_cli::mxmlc_args::MxmlcArgs;
use mxmlc_cli::cli::args::Args;

use super::equivalence_map::from_old;

pub fn argv(raw: &[&str]) -> Vec<String> {
    raw.iter().map(std::string::ToString::to_string).collect()
}

/// Parse with the current `mxmlc-cli` driver semantics (normalize,
/// `load-config+=` probe, clap parse).
pub fn parse_old(raw: &[String]) -> Result<Args, String> {
    let normalized = mxmlc_cli::cli::args::normalize_java_flags(raw);
    let append = raw.iter().any(|a| a.contains("load-config+="));
    Args::try_parse_from(std::iter::once("mxmlc-cli".to_string()).chain(normalized))
        .map(|mut parsed| {
            parsed.load_config_append = append;
            parsed
        })
        .map_err(|e| e.render().to_string())
}

/// The guardrail assertion for one argv matrix row.
pub fn assert_equiv(raw: &[&str]) {
    let raw = argv(raw);
    // Normalization must be token-identical.
    assert_eq!(
        mxmlc_cli::cli::args::normalize_java_flags(&raw),
        flex_config_cli::normalize::normalize_java_flags(&raw),
        "normalize mismatch for {raw:?}"
    );
    // AmbiguousParse verdicts must agree (on the normalized argv).
    let normalized = flex_config_cli::normalize::normalize_java_flags(&raw);
    assert_eq!(
        mxmlc_cli::cli::args::ambiguous_list_var(&normalized),
        flex_config_cli::normalize::ambiguous_list_var(&normalized),
        "ambiguous mismatch for {raw:?}"
    );
    let old = parse_old(&raw);
    let new = MxmlcArgs::parse_compat(&raw).map_err(|e| e.render().to_string());
    match (&old, &new) {
        (Ok(old_parsed), Ok(new_parsed)) => {
            assert_eq!(
                from_old(old_parsed),
                *new_parsed,
                "parse mismatch for {raw:?}"
            );
        }
        (Err(old_err), Err(new_err)) => {
            // Identical rejection: both sides refused the argv. (The
            // driver maps clap errors to reference lines identically
            // in slice 2; here we pin accept/reject equivalence.)
            let _ = (old_err, new_err);
        }
        _ => panic!(
            "accept/reject divergence for {raw:?}: old_ok={} new_ok={}",
            old.is_ok(),
            new.is_ok()
        ),
    }
}

#[test]
fn split_multi_matches_old() {
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec![""],
        vec!["a"],
        vec!["a,b", "c"],
        vec![" a , ", ",b"],
    ];
    for case in cases {
        let values = argv(&case);
        assert_eq!(
            mxmlc_cli::cli::args::split_multi(&values),
            flex_config_cli::normalize::split_multi(&values),
            "split_multi mismatch for {values:?}"
        );
    }
}

#[test]
fn ambiguous_parse_triggers_match() {
    let triggers: Vec<(&[&str], Option<&str>)> = vec![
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
    for (raw, want) in triggers {
        let raw = argv(raw);
        let old_norm = mxmlc_cli::cli::args::normalize_java_flags(&raw);
        let new_norm = flex_config_cli::normalize::normalize_java_flags(&raw);
        assert_eq!(old_norm, new_norm, "normalize mismatch for {raw:?}");
        assert_eq!(
            flex_config_cli::normalize::ambiguous_list_var(&new_norm),
            want,
            "ambiguous verdict for {raw:?}"
        );
        assert_eq!(
            mxmlc_cli::cli::args::ambiguous_list_var(&old_norm),
            want,
            "old ambiguous verdict for {raw:?}"
        );
    }
}
