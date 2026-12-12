//! Java map/set ordering fixtures (bucket order at the reference capacity).

use compc_cli::order::{UnitDefs, set_order, visit_order};

fn unit(def: &str) -> UnitDefs {
    UnitDefs {
        defs: vec![def.to_string()],
        inheritance: Vec::new(),
    }
}

#[test]
fn script_order_matches_reference_hashmap_walk() {
    let units = [
        unit("com.acme:Bar"),
        unit("com.acme:Foo"),
        unit(
            "_aac6cb43e3fb6c08003012bc2f731fec77bd80f6ee772b79d00bb429ac61769c_flash_display_Sprite",
        ),
    ];
    // 257 playerglobal definitions fix the reference table capacity (512).
    assert_eq!(visit_order(&units, 257, Some(2)), [0, 1, 2]);
}

#[test]
fn singleton_set_order_is_identity() {
    let ids = vec!["Object".to_string()];
    assert_eq!(set_order(&ids), ids);
}
