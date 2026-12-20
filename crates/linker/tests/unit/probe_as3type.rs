//! Dependency-resolution report tests (as3type slice): rendering an
//! empty report and ext-vs-missing classification, plus
//! `link::unresolved_symbols_with_framework` tracking. Assertions
//! are structural (content/kind membership), not dump-shape pins.

use std::collections::HashSet;

use flex_linker::link::{LinkUnit, unresolved_symbols_with_framework};
use flex_linker::link_report::{LinkReport, render_link_report};

#[test]
fn empty_report_renders_no_scripts_or_ids() {
    let text = render_link_report(&LinkReport::default());
    assert!(text.starts_with("<report>"), "{text}");
    assert!(
        text.contains("<scripts>") && text.contains("</scripts>"),
        "{text}"
    );
    assert!(
        text.contains("<external-defs>") && text.contains("</external-defs>"),
        "{text}"
    );
    for absent in ["<script ", "<def ", "<pre ", "<dep ", "<ext ", "<missing "] {
        assert!(
            !text.contains(absent),
            "empty report carries {absent}:\n{text}"
        );
    }
    // Negative: one external must appear (and only there).
    let one = LinkReport {
        externals: vec!["Object".to_string()],
        ..LinkReport::default()
    };
    let text = render_link_report(&one);
    assert_eq!(text.matches("<ext id=\"Object\" />").count(), 1, "{text}");
    assert!(!text.contains("<script "), "{text}");
}

#[test]
fn report_renders_ext_and_missing_under_their_own_kinds() {
    // `externals` = extdefs ∩ unresolved, `missing` = unresolved −
    // extdefs: the kind, not just the id, carries the classification.
    let report = LinkReport {
        scripts: vec![],
        externals: vec!["flash.display:Sprite".to_string()],
        missing: vec!["pkg.Missing".to_string()],
    };
    let text = render_link_report(&report);
    assert_eq!(
        text.matches("<ext id=\"flash.display:Sprite\" />").count(),
        1,
        "{text}"
    );
    assert_eq!(
        text.matches("<missing id=\"pkg.Missing\" />").count(),
        1,
        "{text}"
    );
    assert!(
        !text.contains("<missing id=\"flash.display:Sprite\""),
        "{text}"
    );
    assert!(!text.contains("<ext id=\"pkg.Missing\""), "{text}");
    assert!(!text.contains("<script "), "{text}");
    // Swapping the classification changes the rendering (not vacuous).
    let swapped = LinkReport {
        scripts: vec![],
        externals: vec!["pkg.Missing".to_string()],
        missing: vec!["flash.display:Sprite".to_string()],
    };
    let other = render_link_report(&swapped);
    assert_ne!(text, other);
    assert!(other.contains("<ext id=\"pkg.Missing\" />"), "{other}");
}

#[test]
fn unresolved_excludes_externs_and_deduplicates() {
    // A name found in extdefs is unresolved-but-external (filtered
    // from missing); an unknown name joins unresolved once.
    let mut main = LinkUnit::new("Main.as", &["Main"], vec![1], true);
    main.inherits
        .push(flex_ids::QName::parse_any("pkg.Missing"));
    main.inherits
        .push(flex_ids::QName::parse_any("pkg.Missing"));
    main.references
        .push(flex_ids::QName::parse_any("flash.externals:Widget"));
    main.references
        .push(flex_ids::QName::parse_any("pkg.Missing"));
    let externs: HashSet<String> = ["flash.externals:Widget".to_string()].into_iter().collect();
    let missing = unresolved_symbols_with_framework(&[main], &[], None, &externs);
    assert_eq!(missing, vec!["pkg.Missing".to_string()]);
}
