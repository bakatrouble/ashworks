// SPDX-License-Identifier: LGPL-3.0-or-later
//! Leaf model items (Nan/DNan/Global/
//! Invalid/Unparsed/NameSpace/FindDef/NewActivation/
//! StoreNewActivation/FilteredCheck/HasNext/In/
//! DefaultXmlNamespace/Class/Package/EscapeX*/NullCoalesce).

use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::model::class_avm2_item::ClassAvm2Item;
use ffdec_lib::flash::abc::avm2::model::convert_avm2_item::ConvertAvm2Item;
use ffdec_lib::flash::abc::avm2::model::d_nan_avm2_item::DNanAvm2Item;
use ffdec_lib::flash::abc::avm2::model::default_xml_namespace::DefaultXmlNamespace;
use ffdec_lib::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::escape_x_attr_avm2_item::EscapeXAttrAvm2Item;
use ffdec_lib::flash::abc::avm2::model::escape_x_elem_avm2_item::EscapeXElemAvm2Item;
use ffdec_lib::flash::abc::avm2::model::filtered_check_avm2_item::FilteredCheckAvm2Item;
use ffdec_lib::flash::abc::avm2::model::find_def_avm2_item::FindDefAvm2Item;
use ffdec_lib::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use ffdec_lib::flash::abc::avm2::model::in_avm2_item::InAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::invalid_avm2_item::InvalidAvm2Item;
use ffdec_lib::flash::abc::avm2::model::name_space_avm2_item::NameSpaceAvm2Item;
use ffdec_lib::flash::abc::avm2::model::nan_avm2_item::NanAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use ffdec_lib::flash::abc::avm2::model::unparsed_avm2_item::UnparsedAvm2Item;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::binary_op::BinaryOp;
use ffdec_lib::graph::model::exit_item::is_exit_item;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::model::not_item::NotItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn nan_and_dnan_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let nan = NanAvm2Item::new(None, None);
    assert_eq!(render(&nan, &local_data), "NaN");
    assert!(nan.is_simple_value());
    assert!(nan.has_return_value());
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(nan.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(nan.arena_copy()))
            )),
            &local_data
        ),
        "Number"
    );
    assert_eq!(nan.java_hash_code(), 3);

    let dnan = DNanAvm2Item::new(None, None);
    assert_eq!(render(&dnan, &local_data), "NaN");
    assert!(dnan.is_simple_value());
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(dnan.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(dnan.arena_copy()))
            )),
            &local_data
        ),
        "decimal"
    );
}

#[test]
fn global_invalid_unparsed_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let global = GlobalAvm2Item::new(None, None);
    assert_eq!(render(&global, &local_data), "global");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(global.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(global.arena_copy()))
            )),
            &local_data
        ),
        "global"
    );
    assert!(global.has_return_value());
    // Java GlobalAVM2Item.getResult: ObjectType
    // displaying "global" (landed 6e-108).
    assert!(matches!(global.get_result(), Some(EcmaValue::Object(_))));

    let invalid = InvalidAvm2Item::new(None, None, "bad".to_string());
    assert_eq!(render(&invalid, &local_data), "§§invalid(\"bad\")");
    assert!(is_exit_item(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(invalid.arena_copy())
    )));
    assert!(invalid.has_side_effect());
    assert!(!invalid.has_return_value());

    let unparsed = UnparsedAvm2Item::new(None, None, "raw text".to_string());
    assert_eq!(render(&unparsed, &local_data), "raw text");
    assert!(!unparsed.has_return_value());
}

#[test]
fn namespace_and_finddef_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let star = NameSpaceAvm2Item::new(None, None, 0);
    assert_eq!(render(&star, &local_data), "*");

    let pkg = NameSpaceAvm2Item::new(None, None, 1);
    assert_eq!(render(&pkg, &local_data), "new Namespace(\"com.example\")");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(pkg.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(pkg.arena_copy()))
            )),
            &local_data
        ),
        "Namespace"
    );

    let find_def = FindDefAvm2Item::new(None, None, 1);
    assert_eq!(render(&find_def, &local_data), "com.example");
}

#[test]
fn activation_marker_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let new_activation = NewActivationAvm2Item::new(None, None);
    assert_eq!(render(&new_activation, &local_data), "§§newactivation()");
    assert!(new_activation.has_return_value());

    let mut store = StoreNewActivationAvm2Item::new(None, None, 3);
    store.reg_index = 4;
    assert_eq!(render(&store, &local_data), "");
    assert!(store.is_empty());
    assert!(!store.needs_semicolon());
    assert!(!store.has_return_value());
}

#[test]
fn checkfilter_hasnext_in_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let filtered = FilteredCheckAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
    );
    assert_eq!(render(&filtered, &local_data), "§§checkfilter(5)");

    let has_next = HasNextAvm2Item::new(
        None,
        None,
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(1))),
        Some(ffdec_lib::graph::item_arena::alloc_current(int_item(5))),
    );
    assert_eq!(render(&has_next, &local_data), "§§hasnext(5,1)");
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(has_next.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(has_next.arena_copy()))
            )),
            &local_data
        ),
        "Boolean"
    );

    let has_next_null = HasNextAvm2Item::new(None, None, None, None);
    assert_eq!(render(&has_next_null, &local_data), "§§hasnext(null,null)");

    let in_item = InAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(render(&in_item, &local_data), "1 in 2");

    let dxns = DefaultXmlNamespace::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
    );
    assert_eq!(render(&dxns, &local_data), "default xml namespace = 5");
    assert!(!dxns.has_return_value());
}

#[test]
fn class_and_package_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let by_chain =
        ClassAvm2Item::new_with_name(DottedChain::parse_with_suffix(Some("com.example.Foo")));
    assert_eq!(render(&by_chain, &local_data), "Foo");
    assert!(!by_chain.has_return_value());
    // Java ClassAVM2Item.getResultAsBoolean == true
    // constant override (6e-104).
    assert!(by_chain.get_result_as_boolean());

    let by_index = ClassAvm2Item::new_with_multiname_index(3);
    assert_eq!(render(&by_index, &local_data), "Foo");

    // NotItem negation goes through the trait hook:
    // !this is false (This overrides to constant true),
    // where the pre-6e-104 result-based computation
    // gave true. Faithful per NotItem.java:54.
    let not_this = NotItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(ThisAvm2Item::new(
            None, None, None, false, false,
        ))),
    );
    assert!(!not_this.get_result_as_boolean());
    assert_eq!(not_this.get_result(), Some(EcmaValue::Bool(false)));
    let not_zero = NotItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(0)),
    );
    assert!(not_zero.get_result_as_boolean());
}

#[test]
fn escape_and_null_coalesce_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let attr = EscapeXAttrAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
    );
    assert_eq!(render(&attr, &local_data), "{5}");

    let elem = EscapeXElemAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(5)),
    );
    assert_eq!(render(&elem, &local_data), "{5}");
    // Java cross-class equals: same wrapped value.
    let attr_dyn: &dyn GraphTargetItem = &attr;
    let elem_dyn: &dyn GraphTargetItem = &elem;
    assert!(attr_dyn.item_equals(&std::rc::Rc::new(Box::new(elem.arena_copy()))));
    assert!(elem_dyn.item_equals(&std::rc::Rc::new(Box::new(attr.arena_copy()))));

    let coalesce = NullCoalesceAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ffdec_lib::graph::item_arena::alloc_current(int_item(2)),
    );
    assert_eq!(render(&coalesce, &local_data), "1 ?? 2");
    assert_eq!(coalesce.get_operator(), "??");
    assert!(coalesce.get_operator_instruction().is_empty());
    assert_eq!(
        render(
            &**ffdec_lib::graph::unit_arena::must_rc(coalesce.return_type(
                ffdec_lib::graph::item_arena::alloc_current(Box::new(coalesce.arena_copy()))
            )),
            &local_data
        ),
        "int"
    );
}

#[test]
fn append_try_coerce_family() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    // NotItem elision (Java NotItem.toString): in a Boolean
    // context !!x prints as x (6e-106).
    let double_not = NotItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(NotItem::new(
            None,
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(int_item(1)),
        ))),
    );
    let boolean_text = double_not
        .tokens_bool(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(double_not.arena_copy())),
            &local_data,
        )
        .render_as3();
    assert_eq!(boolean_text, "1");
    assert_eq!(render(&double_not, &local_data), "!!1");

    // appendTry Convert insertion (GraphTargetItem.java:551):
    // a String-typed value coerced to int wraps in Convert
    // when localData.abc is set; without an ABC it does not.
    let string_item = StringAvm2Item::new(None, None, "x");
    let coerced = string_item
        .tokens_try_coerce(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(string_item.arena_copy())),
            &local_data,
            "int",
            false,
        )
        .render_as3();
    assert_eq!(coerced, "int(\"x\")");
    let no_abc = LocalData::new();
    let plain = string_item
        .tokens_try_coerce(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(string_item.arena_copy())),
            &no_abc,
            "int",
            false,
        )
        .render_as3();
    assert_eq!(plain, "\"x\"");
}

#[test]
fn set_local_handle_set_coerce_unwraps() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    // Java SetTypeIns.handleSetCoerce print unwrap: an
    // int-typed Convert around a Number value assigned to an
    // int variable prints the inner value only (6e-106).
    let convert = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DoubleValueAvm2Item::new(
            None, None, 1.5,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TypeItem::int())),
    );
    let set_int = SetLocalAvm2Item::new(
        None,
        None,
        1,
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            convert,
        ))),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::int(),
        ))),
    );
    assert_eq!(render(&set_int, &local_data), "_loc1_ = 1.5");

    // Mismatched declared type keeps the Convert wrapper.
    let convert = ConvertAvm2Item::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DoubleValueAvm2Item::new(
            None, None, 1.5,
        ))),
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TypeItem::int())),
    );
    let set_string = SetLocalAvm2Item::new(
        None,
        None,
        1,
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            convert,
        ))),
        Some(ffdec_lib::graph::item_arena::alloc_current(Box::new(
            TypeItem::string(),
        ))),
    );
    assert_eq!(render(&set_string, &local_data), "_loc1_ = int(1.5)");
}
