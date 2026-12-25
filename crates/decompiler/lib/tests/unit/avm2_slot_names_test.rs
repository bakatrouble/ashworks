// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slot-name qualification: package form only on the global object.

use std::rc::Rc;

use ffdec_avm2::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_graph::item_arena::alloc_current;
use ffdec_graph::item_enum::GraphItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn boxed(item: impl Into<GraphItem>) -> GraphItem {
    item.into()
}

#[test]
fn slot_names_qualify_only_on_the_global_object() {
    use ffdec_avm2::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
    use ffdec_avm2::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
    use ffdec_swf::dotted_chain::DottedChain;

    let abc_rc = Rc::new(make_abc());
    let mut local_data = make_local_data(&abc_rc);
    local_data.state.fully_qualified_names = vec![DottedChain::parse_with_suffix(Some("myProp"))];
    let slot_of = |object: GraphItem| {
        GetSlotAvm2Item::new(
            None,
            None,
            alloc_current(boxed(LocalRegAvm2Item::new(None, None, 0, None, None))),
            alloc_current(object),
            4,
            Some(1),
            None,
        )
    };
    // A definition on the global object keeps the package form.
    let global = slot_of(boxed(GlobalAvm2Item::new(None, None)));
    assert_eq!(
        render(&boxed(global.arena_copy()), &local_data),
        "com.example.myProp"
    );
    // An activation variable is a plain identifier, never qualified.
    let activation = slot_of(boxed(LocalRegAvm2Item::new(None, None, 0, None, None)));
    assert_eq!(
        render(&boxed(activation.arena_copy()), &local_data),
        "myProp"
    );
}
