// SPDX-License-Identifier: LGPL-3.0-or-later
//! Property-name printing: reserved words after `.` and
//! implicit-`this` namespace qualifiers.

use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_avm2::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use ffdec_avm2::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use ffdec_avm2::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_graph::item_arena::alloc_current;
use ffdec_graph::item_enum::GraphItem;

#[test]
fn reserved_word_property_prints_unescaped_after_dot() {
    let mut abc = make_abc();
    abc.pool.strings.push(b"default".to_vec());
    let name_index = i32::try_from(abc.pool.strings.len() - 1).expect("index");
    abc.pool.multinames.push(Multiname::QName {
        ns: 1,
        name: u32::try_from(name_index).expect("index"),
    });
    let multiname_index = i32::try_from(abc.pool.multinames.len() - 1).expect("index");
    let abc_rc = Rc::new(abc);
    let local_data = make_local_data(&abc_rc);
    let full = FullMultinameAvm2Item::new_no_name(true, None, None, multiname_index, None);
    let tokens = full.tokens_full(&local_data.shared, &local_data.state, true, None, false);
    assert_eq!(tokens.render_as3(), "default");
}

#[test]
fn implicit_this_namespace_qualifier_prints_bare() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);
    let ns_name = alloc_current(GraphItem::from(Box::new(
        FullMultinameAvm2Item::new_no_name(true, None, None, 1, None),
    )));
    let this = alloc_current(GraphItem::from(Box::new(ThisAvm2Item::new(
        None, None, None, false, false,
    ))));
    let ns = alloc_current(GraphItem::from(Box::new(GetPropertyAvm2Item::new(
        None, None, this, ns_name, None, None, false,
    ))));
    let full = FullMultinameAvm2Item::new_with_namespace(true, None, None, 1, None, None, Some(ns));
    let text = render(&GraphItem::from(full.arena_copy()), &local_data);
    assert!(!text.contains("this."), "qualifier kept receiver: {text}");
    assert!(text.contains("::"), "qualifier lost: {text}");
}
