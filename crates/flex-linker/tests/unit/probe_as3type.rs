//! Java probe adaptations (as3type slice): `DependencyWalker`
//! (`DependencyWalker.java:44-125,248-285,287-347`) — `dump` over an
//! empty `LinkState`, and `resolve`'s unresolved tracking for
//! missing vs external names. The Rust analogues are
//! `link_report::render_link_report` and
//! `link::unresolved_symbols_with_framework`. The `LinkState`
//! constructor checks (duplicate linkable / multiple definitions /
//! partial externs, `:46-87`) and the null-seeds traverse entry
//! (`:133-152`) have no direct Rust equivalent (gap ledger).

use std::collections::HashSet;

use flex_linker::link::{LinkUnit, unresolved_symbols_with_framework};
use flex_linker::link_report::{LinkReport, render_link_report};

#[test]
fn empty_report_dump_matches_java_empty_link_state() {
    // `dump` on an empty state (`DependencyWalker.java:287-347`):
    // no scripts visited, both sets empty but non-null, so the
    // `<external-defs>` block renders empty between the tags.
    let text = render_link_report(&LinkReport::default());
    assert_eq!(
        text,
        "<report>\n  <scripts>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n"
    );
}

#[test]
fn report_dump_renders_ext_and_missing_lines() {
    // The payload fields are the dump's two filtered sets
    // (`LinkReport.externals` = extdefs ∩ unresolved,
    // `missing` = unresolved − extdefs; `DependencyWalker.java:323-342`):
    // externs render `<ext/>`, non-extern unresolveds `<missing/>`.
    let report = LinkReport {
        scripts: vec![],
        externals: vec!["flash.display:Sprite".to_string()],
        missing: vec!["pkg.Missing".to_string()],
    };
    let text = render_link_report(&report);
    assert_eq!(
        text,
        "<report>\n  <scripts>\n  </scripts>\n  <external-defs>\n    <ext id=\"flash.display:Sprite\" />\n    <missing id=\"pkg.Missing\" />\n  </external-defs>\n</report>\n"
    );
}

#[test]
fn unresolved_excludes_externs_and_deduplicates() {
    // `resolve` (`DependencyWalker.java:248-285`): a name found in
    // extdefs with `allowExternal` is recorded unresolved-but-external
    // (and filtered from the missing list at report time,
    // `FlexMovie.java:261-277`); an unknown name joins the unresolved
    // set once however often it is referenced.
    let mut main = LinkUnit::new("Main.as", &["Main"], vec![1], true);
    main.inherits.push("pkg.Missing".to_string());
    main.inherits.push("pkg.Missing".to_string());
    main.references.push("flash.externals:Widget".to_string());
    main.references.push("pkg.Missing".to_string());
    let externs: HashSet<String> = ["flash.externals:Widget".to_string()].into_iter().collect();
    let missing = unresolved_symbols_with_framework(&[main], &[], None, &externs);
    assert_eq!(missing, vec!["pkg.Missing".to_string()]);
}
