//! SWC write-path ordering fixtures: declaration order seeds the
//! visit walk (phase-out of the former Java map/set bucket-order
//! emulation); prerequisites still visit first.

use flex_compiler::compc::order::{UnitDefs, set_order, visit_order};

fn unit(def: &str) -> UnitDefs {
    UnitDefs {
        defs: vec![def.to_string()],
        inheritance: Vec::new(),
    }
}

#[test]
fn script_order_is_declaration_order_with_root_last() {
    let units = [
        unit("com.acme:Bar"),
        unit("com.acme:Foo"),
        unit(
            "_aac6cb43e3fb6c08003012bc2f731fec77bd80f6ee772b79d00bb429ac61769c_flash_display_Sprite",
        ),
    ];
    // External counts no longer perturb the order.
    assert_eq!(visit_order(&units, 257, Some(2)), [0, 1, 2]);
    assert_eq!(visit_order(&units, 0, Some(2)), [0, 1, 2]);
    assert_eq!(visit_order(&units, 257, None), [0, 1, 2]);
}

#[test]
fn prerequisites_visit_before_dependents() {
    let mut base = unit("com.acme:Base");
    base.inheritance = Vec::new();
    let mut child = unit("com.acme:Child");
    child.inheritance = vec!["com.acme:Base".to_string()];
    // Declaration order is child-first; DFS still emits base first.
    let units = [child, base];
    assert_eq!(visit_order(&units, 3, None), [1, 0]);
}

#[test]
fn set_order_preserves_supplied_order() {
    let ids = vec![
        "com.acme:Foo".to_string(),
        "com.acme:Bar".to_string(),
        "Object".to_string(),
    ];
    assert_eq!(set_order(&ids), ids);
    assert_eq!(set_order(&["Object".to_string()]), ["Object"]);
}
