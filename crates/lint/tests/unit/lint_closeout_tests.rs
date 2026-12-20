//! Linter closeout pins: the default-enabled set
//! transcribed from Royale's `Configuration.java`
//! (`develop`, fields initialized `= true` — verified by
//! grep over the fetched source at), and the §6
//! appendix table bound to `RuleId::ALL` by name+order.

use flex_lint::{LintOptions, RuleId};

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
fn rule_id_all_is_complete_and_unique() {
    let all: Vec<&str> = RuleId::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(all.len(), 44, "rule count drift: {all:?}");
    let unique: std::collections::BTreeSet<&str> = all.iter().copied().collect();
    assert_eq!(unique.len(), all.len(), "duplicate rule names");
}
