//! `SymbolTable` snapshot invalidation regressions (public API
//! only): the published [`flex_compiler_core::SymbolIndex`]
//! must observe every registry mutation — source replacements
//! and remove+insert sequences at equal map size included —
//! while previously handed-out `Arc`s stay immutable.

use std::sync::Arc;

use flex_compiler_core::SymbolTable;
use flex_ids::{QName, Symbol};

fn intern(source: &str) -> Symbol {
    Symbol::intern(source)
}

#[test]
fn source_replacement_invalidates_snapshot_and_old_arc_keeps_old_source() {
    let mut symbols = SymbolTable::default();
    let qname = QName::parse_any("pkg.Widget");
    assert!(symbols.define(&qname, "old/Widget.as"));
    let before = symbols.snapshot_arc();
    assert_eq!(before.lookup(&qname), Some(intern("old/Widget.as")));

    assert!(symbols.set_source(&qname, "new/Widget.as"));
    let after = symbols.snapshot_arc();
    assert!(!Arc::ptr_eq(&before, &after), "replacement must republish");
    assert_eq!(before.lookup(&qname), Some(intern("old/Widget.as")));
    assert_eq!(after.lookup(&qname), Some(intern("new/Widget.as")));
}

#[test]
fn remove_plus_insert_at_equal_size_invalidates_snapshot() {
    let mut symbols = SymbolTable::default();
    let widget = QName::parse_any("pkg.Widget");
    let gadget = QName::parse_any("pkg.Gadget");
    assert!(symbols.define(&widget, "Widget.as"));
    assert!(symbols.define(&gadget, "Gadget.as"));
    let before = symbols.snapshot_arc();
    assert_eq!(before.definitions().len(), 2);

    // Equal-size mutation pair: remove one key, insert another.
    assert_eq!(
        symbols.remove_definition(&widget),
        Some(intern("Widget.as"))
    );
    let sprocket = QName::parse_any("pkg.Sprocket");
    assert!(symbols.define(&sprocket, "Sprocket.as"));

    let after = symbols.snapshot_arc();
    assert!(
        !Arc::ptr_eq(&before, &after),
        "equal-size swap must republish"
    );
    assert_eq!(after.definitions().len(), 2);
    assert_eq!(after.lookup(&widget), None);
    assert_eq!(after.lookup(&sprocket), Some(intern("Sprocket.as")));
    // The previously handed-out snapshot is untouched.
    assert_eq!(before.lookup(&widget), Some(intern("Widget.as")));
    assert_eq!(before.lookup(&sprocket), None);
}

#[test]
fn publish_snapshot_observes_replacement() {
    let mut symbols = SymbolTable::default();
    let qname = QName::parse_any("pkg.Widget");
    assert!(symbols.define(&qname, "old/Widget.as"));
    symbols.publish_snapshot();
    let before = symbols.snapshot_arc();

    assert!(symbols.set_source(&qname, "new/Widget.as"));
    symbols.publish_snapshot();
    let after = symbols.snapshot_arc();
    assert!(!Arc::ptr_eq(&before, &after));
    assert_eq!(after.lookup(&qname), Some(intern("new/Widget.as")));
}

#[test]
fn no_change_mutations_keep_snapshot_identity() {
    let mut symbols = SymbolTable::default();
    let qname = QName::parse_any("pkg.Widget");
    assert!(symbols.define(&qname, "Widget.as"));
    let before = symbols.snapshot_arc();

    // First-wins duplicate, same-source replacement, and removing
    // an absent key are all no-ops: no spurious rebuild.
    assert!(!symbols.define(&qname, "other/Widget.as"));
    assert!(!symbols.set_source(&qname, "Widget.as"));
    assert_eq!(
        symbols.remove_definition(&QName::parse_any("pkg.Missing")),
        None
    );

    let after = symbols.snapshot_arc();
    assert!(
        Arc::ptr_eq(&before, &after),
        "no-op mutations must not rebuild"
    );
    assert_eq!(after.lookup(&qname), Some(intern("Widget.as")));
}

#[test]
fn owner_def_suffix_index_follows_replacement() {
    let mut symbols = SymbolTable::default();
    let qname = QName::parse_any("pkg.Widget");
    assert!(symbols.define(&qname, "old/Widget.as"));
    let before = symbols.snapshot_arc();
    assert_eq!(
        before.owner_def(&QName::parse_any("Widget")),
        Some(("old/Widget.as".to_string(), "pkg.Widget".to_string()))
    );

    assert!(symbols.set_source(&qname, "new/Widget.as"));
    let after = symbols.snapshot_arc();
    assert_eq!(
        after.owner_def(&QName::parse_any("Widget")),
        Some(("new/Widget.as".to_string(), "pkg.Widget".to_string()))
    );
    assert_eq!(
        before.owner_def(&QName::parse_any("Widget")),
        Some(("old/Widget.as".to_string(), "pkg.Widget".to_string()))
    );
}
