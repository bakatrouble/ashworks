//! Linter closeout pins (FU15): the default-enabled set
//! transcribed from Royale's `Configuration.java`
//! (`develop`, fields initialized `= true` — verified by
//! grep over the fetched source at FU15), and the §6
//! appendix table bound to `RuleId::ALL` by name+order.

use flex_sdk_cli::asformat::{LintOptions, RuleId};
use std::path::Path;

#[test]
fn default_enabled_set_matches_royale_configuration() {
    // Transcribed from linter Configuration.java (develop):
    // exactly these eight boolean fields initialize true;
    // every other rule field initializes false, the two
    // integer options initialize 0/unset, and
    // line-comment-position initializes null.
    let expected: Vec<&str> = vec![
        "empty-statement",
        "no-duplicate-keys",
        "no-if-boolean",
        "no-leading-zero",
        "no-sparse-array",
        "no-with",
        "unsafe-negation",
        "valid-typeof",
    ]
    .into_iter()
    .collect();
    let opts = LintOptions::default();
    let mut names: Vec<&str> = opts.enabled.iter().map(|r| r.name()).collect();
    names.sort_unstable();
    let mut expected_sorted = expected.clone();
    expected_sorted.sort_unstable();
    assert_eq!(names, expected_sorted);
    assert_eq!(opts.max_params, None);
    assert_eq!(opts.max_block_depth, None);
    assert_eq!(opts.line_comment_position, None);
}

#[test]
fn appendix_table_matches_rule_id_all() {
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/workflow/formatter-linter.md");
    let text = std::fs::read_to_string(&doc).unwrap();
    let appendix = text
        .split("## Appendix: Royale linter rules (docs page defaults)")
        .nth(1)
        .expect("appendix heading present");
    let mut names = Vec::new();
    for line in appendix.lines() {
        if h2(line) {
            break;
        }
        if let Some(rest) = line.strip_prefix("| `-")
            && let Some(end) = rest.find('`')
        {
            names.push(&rest[..end]);
        }
    }
    let all: Vec<&str> = RuleId::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(names.len(), 44, "appendix row count drift: {names:?}");
    assert_eq!(names, all, "appendix order/set drift vs RuleId::ALL");
}

fn h2(line: &str) -> bool {
    line.starts_with("## ") && !line.starts_with("###")
}
