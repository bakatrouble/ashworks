// SPDX-License-Identifier: LGPL-3.0-or-later
//! Leaf model items (Nan/DNan/Global/
//! Invalid/Unparsed/NameSpace/FindDef/NewActivation/
//! StoreNewActivation/FilteredCheck/HasNext/In/
//! DefaultXmlNamespace/Class/Package/EscapeX*/NullCoalesce).

use ash_ast::as2::ast::BinaryOperator;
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
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::binary_op::BinaryOp;
use ffdec_lib::graph::model::exit_item::is_exit_item;
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::model::not_item::NotItem;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;

use crate::avm2_property_fixture::{make_abc, make_local_data, render};
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::unit_arena::must_rc;

/// Wrap a concrete item value as a `GraphItem`.
fn boxed(item: impl Into<GraphItem>) -> GraphItem {
    item.into()
}

fn int_item(value: i32) -> GraphItem {
    boxed(IntegerValueAvm2Item::new(None, None, value))
}

#[test]
fn nan_and_dnan_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let nan = NanAvm2Item::new(None, None);
    assert_eq!(render(&boxed(nan.arena_copy()), &local_data), "NaN");
    assert!(nan.is_simple_value());
    assert!(boxed(nan.arena_copy()).has_return_value());
    assert_eq!(
        render(
            &must_rc(boxed(nan.arena_copy()).return_type(alloc_current(boxed(nan.arena_copy())))),
            &local_data
        ),
        "Number"
    );
    assert_eq!(nan.java_hash_code(), 3);

    let dnan = DNanAvm2Item::new(None, None);
    assert_eq!(render(&boxed(dnan.arena_copy()), &local_data), "NaN");
    assert!(dnan.is_simple_value());
    assert_eq!(
        render(
            &must_rc(boxed(dnan.arena_copy()).return_type(alloc_current(boxed(dnan.arena_copy())))),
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
    assert_eq!(render(&boxed(global.arena_copy()), &local_data), "global");
    assert_eq!(
        render(
            &must_rc(
                boxed(global.arena_copy()).return_type(alloc_current(boxed(global.arena_copy())))
            ),
            &local_data
        ),
        "global"
    );
    assert!(boxed(global.arena_copy()).has_return_value());
    // Java GlobalAVM2Item.getResult: ObjectType
    // displaying "global" (landed 6e-108).
    assert!(matches!(
        boxed(global.arena_copy()).get_result(),
        Some(EcmaValue::Object(_))
    ));

    let invalid = InvalidAvm2Item::new(None, None, "bad".to_string());
    assert_eq!(
        render(&boxed(invalid.arena_copy()), &local_data),
        "§§invalid(\"bad\")"
    );
    assert!(is_exit_item(alloc_current(boxed(invalid.arena_copy()))));
    assert!(boxed(invalid.arena_copy()).has_side_effect());
    assert!(!boxed(invalid.arena_copy()).has_return_value());

    let unparsed = UnparsedAvm2Item::new(None, None, "raw text".to_string());
    assert_eq!(
        render(&boxed(unparsed.arena_copy()), &local_data),
        "raw text"
    );
    assert!(!boxed(unparsed.arena_copy()).has_return_value());
}

#[test]
fn namespace_and_finddef_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let star = NameSpaceAvm2Item::new(None, None, 0);
    assert_eq!(render(&boxed(star.arena_copy()), &local_data), "*");

    let pkg = NameSpaceAvm2Item::new(None, None, 1);
    assert_eq!(
        render(&boxed(pkg.arena_copy()), &local_data),
        "new Namespace(\"com.example\")"
    );
    assert_eq!(
        render(
            &must_rc(boxed(pkg.arena_copy()).return_type(alloc_current(boxed(pkg.arena_copy())))),
            &local_data
        ),
        "Namespace"
    );

    let find_def = FindDefAvm2Item::new(None, None, 1);
    assert_eq!(
        render(&boxed(find_def.arena_copy()), &local_data),
        "com.example"
    );
}

#[test]
fn activation_marker_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let new_activation = NewActivationAvm2Item::new(None, None);
    assert_eq!(
        render(&boxed(new_activation.arena_copy()), &local_data),
        "§§newactivation()"
    );
    assert!(boxed(new_activation.arena_copy()).has_return_value());

    let mut store = StoreNewActivationAvm2Item::new(None, None, 3);
    store.reg_index = 4;
    assert_eq!(render(&boxed(store.arena_copy()), &local_data), "");
    assert!(boxed(store.arena_copy()).is_empty());
    assert!(!boxed(store.arena_copy()).needs_semicolon());
    assert!(!boxed(store.arena_copy()).has_return_value());
}

#[test]
fn checkfilter_hasnext_in_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let filtered = FilteredCheckAvm2Item::new(None, None, alloc_current(int_item(5)));
    assert_eq!(
        render(&boxed(filtered.arena_copy()), &local_data),
        "§§checkfilter(5)"
    );

    let has_next = HasNextAvm2Item::new(
        None,
        None,
        Some(alloc_current(int_item(1))),
        Some(alloc_current(int_item(5))),
    );
    assert_eq!(
        render(&boxed(has_next.arena_copy()), &local_data),
        "§§hasnext(5, 1)"
    );
    assert_eq!(
        render(
            &must_rc(
                boxed(has_next.arena_copy())
                    .return_type(alloc_current(boxed(has_next.arena_copy())))
            ),
            &local_data
        ),
        "Boolean"
    );

    let has_next_null = HasNextAvm2Item::new(None, None, None, None);
    assert_eq!(
        render(&boxed(has_next_null.arena_copy()), &local_data),
        "§§hasnext(null, null)"
    );

    let in_item = InAvm2Item::new(
        None,
        None,
        alloc_current(int_item(1)),
        alloc_current(int_item(2)),
    );
    assert_eq!(render(&boxed(in_item.arena_copy()), &local_data), "1 in 2");

    let dxns = DefaultXmlNamespace::new(None, None, alloc_current(int_item(5)));
    assert_eq!(
        render(&boxed(dxns.arena_copy()), &local_data),
        "default xml namespace = 5;"
    );
    assert!(!boxed(dxns.arena_copy()).has_return_value());
}

#[test]
fn class_and_package_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let by_chain =
        ClassAvm2Item::new_with_name(DottedChain::parse_with_suffix(Some("com.example.Foo")));
    assert_eq!(render(&boxed(by_chain.arena_copy()), &local_data), "Foo");
    assert!(!boxed(by_chain.arena_copy()).has_return_value());
    // Java ClassAVM2Item.getResultAsBoolean == true
    // constant override (6e-104).
    assert!(boxed(by_chain.arena_copy()).get_result_as_boolean());

    let by_index = ClassAvm2Item::new_with_multiname_index(3);
    assert_eq!(render(&boxed(by_index.arena_copy()), &local_data), "Foo");

    // NotItem negation goes through the trait hook:
    // !this is false (This overrides to constant true),
    // where the pre-6e-104 result-based computation
    // gave true. Faithful per NotItem.java:54.
    let not_this = NotItem::new(
        None,
        None,
        None,
        alloc_current(boxed(ThisAvm2Item::new(None, None, None, false, false))),
    );
    assert!(!boxed(not_this.arena_copy()).get_result_as_boolean());
    assert_eq!(
        boxed(not_this.arena_copy()).get_result(),
        Some(EcmaValue::Bool(false))
    );
    let not_zero = NotItem::new(None, None, None, alloc_current(int_item(0)));
    assert!(boxed(not_zero.arena_copy()).get_result_as_boolean());
}

#[test]
fn escape_and_null_coalesce_items() {
    let abc_rc = Rc::new(make_abc());
    let local_data = make_local_data(&abc_rc);

    let attr = EscapeXAttrAvm2Item::new(None, None, alloc_current(int_item(5)));
    assert_eq!(render(&boxed(attr.arena_copy()), &local_data), "{5}");

    let elem = EscapeXElemAvm2Item::new(None, None, alloc_current(int_item(5)));
    assert_eq!(render(&boxed(elem.arena_copy()), &local_data), "{5}");
    // Java cross-class equals: same wrapped value.
    let attr_owned = boxed(attr.arena_copy());
    let attr_dyn = &attr_owned;
    let elem_owned = boxed(elem.arena_copy());
    let elem_dyn = &elem_owned;
    assert!(attr_dyn.item_equals(&Rc::new(boxed(elem.arena_copy()))));
    assert!(elem_dyn.item_equals(&Rc::new(boxed(attr.arena_copy()))));

    let coalesce = NullCoalesceAvm2Item::new(
        None,
        None,
        alloc_current(int_item(1)),
        alloc_current(int_item(2)),
    );
    assert_eq!(render(&boxed(coalesce.arena_copy()), &local_data), "1 ?? 2");
    assert_eq!(coalesce.get_operator(), BinaryOperator::NullCoalesce);
    assert!(coalesce.get_operator_instruction().is_empty());
    assert_eq!(
        render(
            &must_rc(
                boxed(coalesce.arena_copy())
                    .return_type(alloc_current(boxed(coalesce.arena_copy())))
            ),
            &local_data
        ),
        "int"
    );
}

#[test]
fn append_try_coerce_family() {
    let abc_rc = Rc::new(make_abc());
    let data = make_local_data(&abc_rc);

    // NotItem elision (Java NotItem.toString): in a Boolean
    // context !!x prints as x (6e-106).
    let double_not = NotItem::new(
        None,
        None,
        None,
        alloc_current(boxed(NotItem::new(
            None,
            None,
            None,
            alloc_current(int_item(1)),
        ))),
    );
    let alloc_not = alloc_current(boxed(double_not.arena_copy()));
    let boolean_text = boxed(double_not.arena_copy())
        .tokens_bool(alloc_not, &data.shared, &data.state)
        .render_as3();
    assert_eq!(boolean_text, "1");
    assert_eq!(render(&boxed(double_not.arena_copy()), &data), "!!1");

    // appendTry Convert insertion (GraphTargetItem.java:551):
    // a String-typed value coerced to int wraps in Convert
    // when localData.abc is set; without an ABC it does not.
    let string_item = StringAvm2Item::new(None, None, "x");
    let coerced = boxed(string_item.arena_copy())
        .tokens_try_coerce(
            alloc_current(boxed(string_item.arena_copy())),
            &data.shared,
            &data.state,
            "int",
            false,
        )
        .render_as3();
    assert_eq!(coerced, "int(\"x\")");
    let no_abc = LocalDataParts::new();
    let plain = boxed(string_item.arena_copy())
        .tokens_try_coerce(
            alloc_current(boxed(string_item.arena_copy())),
            &no_abc.shared,
            &no_abc.state,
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
        alloc_current(boxed(DoubleValueAvm2Item::new(None, None, 1.5))),
        alloc_current(boxed(TypeItem::int())),
    );
    let set_int = SetLocalAvm2Item::new(
        None,
        None,
        1,
        Some(alloc_current(boxed(convert))),
        Some(alloc_current(boxed(TypeItem::int()))),
    );
    assert_eq!(
        render(&boxed(set_int.arena_copy()), &local_data),
        "_loc1_ = 1.5"
    );

    // Mismatched declared type keeps the Convert wrapper.
    let convert = ConvertAvm2Item::new(
        None,
        None,
        alloc_current(boxed(DoubleValueAvm2Item::new(None, None, 1.5))),
        alloc_current(boxed(TypeItem::int())),
    );
    let set_string = SetLocalAvm2Item::new(
        None,
        None,
        1,
        Some(alloc_current(boxed(convert))),
        Some(alloc_current(boxed(TypeItem::string()))),
    );
    assert_eq!(
        render(&boxed(set_string.arena_copy()), &local_data),
        "_loc1_ = int(1.5)"
    );
}
