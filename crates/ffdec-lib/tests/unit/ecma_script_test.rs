// SPDX-License-Identifier: LGPL-3.0-or-later
//! `EcmaScript` runtime semantics
//! (EcmaScript.java) — Java `Double.valueOf` parsing,
//! `toPrimitive` object arms (Add), `toUint32`
//! saturation, `parseInt` upstream quirks (verified
//! against the Java method), the URI family quirks
//! (verified against the Java methods), and bundled
//! evaluation behind `CallAVM2Item.getResult`
//! (CallAVM2Item.java:64-195).

use ffdec_lib::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2ItemInputs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::constant_pool::Multiname;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_lib::flash::abc::avm2::model::call_avm2_item::CallAvm2Item;
use ffdec_lib::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::add_avm2_item::AddAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::ecma::array_type::ArrayType;
use ffdec_lib::flash::ecma::ecma_script::{parse_float, parse_int, to_number, to_primitive};
use ffdec_lib::flash::ecma::ecma_script_uri::{
    decode_uri, decode_uri_component, encode_uri, encode_uri_component, escape, unescape,
};
use ffdec_lib::graph::item_enum::GraphItem;

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::flash::abc::avm2::model::new_array_avm2_item::NewArrayAvm2Item;
use ffdec_lib::flash::ecma::EcmaType;
use ffdec_lib::flash::ecma::ecma_compare;
use ffdec_lib::flash::ecma::ecma_equals;
use ffdec_lib::flash::ecma::ecma_script::to_uint32;
use ffdec_lib::flash::ecma::ecma_script::type_string;
use ffdec_lib::flash::ecma::ecma_type_of;
use ffdec_lib::flash::ecma::not_compile_time::NotCompileTime;
use ffdec_lib::flash::ecma::object_type::ObjectType;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::ids_from_boxes;

fn text(value: &str) -> EcmaValue {
    EcmaValue::Str(value.to_string())
}

fn is_nan_number(value: &EcmaValue) -> bool {
    matches!(value, EcmaValue::Number(n) if n.is_nan())
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "table of related grammar assertions"
)]
fn java_double_value_of_grammar() {
    // EcmaScript.toNumber string arm (EcmaScript.java:74-84).
    assert_eq!(to_number(&text("")), 0.0);
    assert_eq!(to_number(&text(" 12 ")), 12.0);
    assert_eq!(to_number(&text("12d")), 12.0);
    assert_eq!(to_number(&text("12f")), 12.0);
    assert_eq!(to_number(&text(".5")), 0.5);
    assert_eq!(to_number(&text("1e3")), 1000.0);
    assert_eq!(to_number(&text("0x1.8p1")), 3.0);
    assert_eq!(to_number(&text("-0x1p-2")), -0.25);
    assert_eq!(to_number(&text("Infinity")), f64::INFINITY);
    assert_eq!(to_number(&text("-Infinity")), f64::NEG_INFINITY);
    assert!(to_number(&text("inf")).is_nan());
    assert!(to_number(&text("12abc")).is_nan());
    assert!(to_number(&text("1_000")).is_nan());
    assert!(to_number(&text("NaN")).is_nan());
    // Hex float without the mandatory binary exponent fails.
    assert!(to_number(&text("0x1.8")).is_nan());
    // EcmaValue::to_number shares the grammar now.
    assert_eq!(text("42").to_number(), 42.0);
    assert_eq!(text("").to_number(), 0.0);
}

#[test]
fn parse_float_is_whole_string() {
    // Java EcmaScript.parseFloat (:636-658) feeds the
    // remainder to Double.parseDouble: trailing junk NaNs.
    assert_eq!(parse_float(&text(" 12.5")), 12.5);
    assert_eq!(parse_float(&text("12.5 ")), 12.5);
    assert!(parse_float(&text("12abc")).is_nan());
    assert!(parse_float(&text("")).is_nan());
    assert!(parse_float(&text("   ")).is_nan());
}

#[test]
fn parse_int_upstream_quirks() {
    let zero = EcmaValue::Number(0.0);
    // First char matches the allowed-digit regex at i=0
    // -> z="" -> NaN (missing-negation scan, :730-735).
    assert!(is_nan_number(&parse_int(&text("123"), &zero)));
    assert!(is_nan_number(&parse_int(&text("  -42"), &zero)));
    // 0x prefix stripped (radix 0), then '1' matches -> NaN.
    assert!(is_nan_number(&parse_int(&text("0x1A"), &zero)));
    // No allowed char at radix 36 (lowercase): the whole
    // string reaches Long.parseLong -> 1295.
    assert_eq!(
        parse_int(&text("zz"), &EcmaValue::Number(36.0)),
        EcmaValue::Number(1295.0)
    );
    // Radix out of range -> NaN.
    assert!(is_nan_number(&parse_int(
        &text("10"),
        &EcmaValue::Number(1.0)
    )));
}

#[test]
fn parse_int_junk_prefix_is_nan() {
    // 'x' does not match, '1' does at i=1 ->
    // z="x" -> Long.parseLong fails; Java throws
    // NumberFormatException, the port returns NaN.
    assert!(is_nan_number(&parse_int(
        &text("x123"),
        &EcmaValue::Number(0.0)
    )));
    // Overflow past i64 in the whole-string path is NaN too.
    assert!(is_nan_number(&parse_int(
        &text("99999999999999999999999"),
        &EcmaValue::Number(36.0)
    )));
}

#[test]
fn to_uint32_saturation_and_mask() {
    // Java (long) cast saturates at 1e20 -> &0xffffffff.
    assert_eq!(EcmaValue::Number(1e20).to_int32(), -1);
    assert_eq!(to_uint32(&EcmaValue::Number(1e20)), u32::MAX);
    assert_eq!(EcmaValue::Number(-1.5).to_int32(), -1);
    assert_eq!(EcmaValue::Number(3.99).to_int32(), 3);
    assert_eq!(EcmaValue::Number(f64::NAN).to_int32(), 0);
    assert_eq!(EcmaValue::Number(f64::INFINITY).to_int32(), 0);
}

#[test]
fn to_primitive_and_add_object_semantics() {
    let object = EcmaValue::Object(ObjectType::empty_object());
    // Hint "" -> ObjectType.toPrimitive() = toString().
    assert_eq!(
        to_primitive(&object, ""),
        EcmaValue::Str("[object Object]".to_string())
    );
    // Hint "Number" -> valueOf -> toNumber(toString) = NaN.
    assert!(matches!(
        to_primitive(&object, "Number"),
        EcmaValue::Number(n) if n.is_nan()
    ));
    let array = EcmaValue::Array(Rc::new(ArrayType::new(vec![
        EcmaValue::Number(1.0),
        EcmaValue::Number(2.0),
    ])));
    assert_eq!(to_primitive(&array, ""), EcmaValue::Str("1,2".to_string()));

    // AddAVM2Item.getResult with an array operand goes
    // through the string branch (AddAVM2Item.java:78-87):
    // toPrimitive("") turns [1,2] into "1,2", so the
    // numeric-looking addition concatenates: "1,2"+"10".
    // (Without toPrimitive the result would be NaN.)
    let array_item = NewArrayAvm2Item::new(
        None,
        None,
        vec![
            alloc_current(GraphItem::from(IntegerValueAvm2Item::new(None, None, 1))),
            alloc_current(Box::new(IntegerValueAvm2Item::new(None, None, 2))),
        ],
    );
    let add = AddAvm2Item::new(
        None,
        None,
        alloc_current(Box::new(array_item)),
        alloc_current(Box::new(IntegerValueAvm2Item::new(None, None, 10))),
    );
    assert_eq!(
        GraphItem::from(add.arena_copy()).get_result(),
        Some(EcmaValue::Str("1,210".to_string()))
    );
}

#[test]
fn uri_family_upstream_quirks() {
    // Verified against the Java methods (EcmaScript.java:738-866).
    assert_eq!(encode_uri_component(&text("a b&c")), "a%20b%26c");
    assert_eq!(
        encode_uri(&text("http://x/y?z=1&k=2")),
        "http://x/y?z=1&k=2"
    );
    assert_eq!(escape(&text("a/b@c d")), "a/b@c%20d");
    assert_eq!(encode_uri_component(&text("é")), "%E9");
    // customDecode drops plain characters (upstream).
    assert_eq!(decode_uri_component(&text("a%20b")), " ");
    // Reserved chars are re-emitted as their %XX text.
    assert_eq!(decode_uri(&text("%41%42")), "%41%42");
    assert_eq!(decode_uri(&text("%26")), "%26");
    assert_eq!(unescape(&text("%40%2F")), "%40%2F");
}

fn bundled_abc_with(name: &str) -> Rc<ash_abc_core::structured::Abc> {
    let mut abc = make_abc();
    abc.pool.strings.push(name.as_bytes().to_vec());
    let name_index = u32::try_from(abc.pool.strings.len() - 1).unwrap_or(u32::MAX);
    abc.pool.multinames.push(Multiname::QName {
        ns: 2,
        name: name_index,
    });
    Rc::new(abc)
}

fn bundled_call_item(name: &str, arguments: Vec<GraphItem>) -> CallAvm2Item {
    let abc_rc = bundled_abc_with(name);
    let constants = Avm2ConstantPool::new(abc_rc.clone());
    let used: HashSet<String> = HashSet::new();
    let multiname_index = abc_rc.pool.multinames.len() - 1;
    let _ = &constants;
    let function = GetLexAvm2Item::new(GetLexAvm2ItemInputs {
        instruction: None,
        line_start_ins: None,
        multiname_index: i32::try_from(multiname_index).unwrap_or(i32::MAX),
        constants: &constants,
        type_item: None,
        call_type: None,
        is_static: false,
        used_deobfuscations: &used,
    });
    assert_eq!(function.get_raw_property_name(), name);
    CallAvm2Item::new(
        None,
        None,
        alloc_current(Box::new(IntegerValueAvm2Item::new(None, None, 0))),
        alloc_current(Box::new(function)),
        ids_from_boxes(arguments),
    )
}

#[test]
fn bundled_call_evaluation() {
    // parseFloat("12.5") = 12.5 (CallAVM2Item.java:75-80).
    let call = bundled_call_item(
        "parseFloat",
        vec![GraphItem::from(StringAvm2Item::new(None, None, "12.5"))],
    );
    assert!(GraphItem::from(call.arena_copy()).is_compile_time());
    assert_eq!(
        GraphItem::from(call.arena_copy()).get_result(),
        Some(EcmaValue::Number(12.5))
    );

    // Number("42") = 42; isNaN("x") = true (toNumber NaN).
    let call = bundled_call_item(
        "Number",
        vec![GraphItem::from(StringAvm2Item::new(None, None, "42"))],
    );
    assert_eq!(
        GraphItem::from(call.arena_copy()).get_result(),
        Some(EcmaValue::Number(42.0))
    );
    let call = bundled_call_item(
        "isNaN",
        vec![GraphItem::from(StringAvm2Item::new(None, None, "x"))],
    );
    assert_eq!(
        GraphItem::from(call.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );

    // int(3.99) truncates via toInt32; uint(-1.5) masks.
    let call = bundled_call_item(
        "int",
        vec![GraphItem::from(DoubleValueAvm2Item::new(None, None, 3.99))],
    );
    assert_eq!(
        GraphItem::from(call.arena_copy()).get_result(),
        Some(EcmaValue::Number(3.0))
    );
    let call = bundled_call_item(
        "uint",
        vec![GraphItem::from(DoubleValueAvm2Item::new(None, None, -1.5))],
    );
    assert_eq!(
        GraphItem::from(call.arena_copy()).get_result(),
        Some(EcmaValue::Number(4_294_967_295.0))
    );

    // parseInt bundled: single arg -> radix 0L; "123"
    // hits the scan quirk -> NaN. With a second arg the
    // radix still reads args[0] (upstream bug :70-72):
    // toInt32("zz") = 0 -> radix 10 path throws.
    let call = bundled_call_item(
        "parseInt",
        vec![GraphItem::from(StringAvm2Item::new(None, None, "123"))],
    );
    assert!(
        GraphItem::from(call.arena_copy())
            .get_result()
            .is_some_and(|v| is_nan_number(&v))
    );

    // encodeURIComponent is bundled too.
    let call = bundled_call_item(
        "encodeURIComponent",
        vec![GraphItem::from(StringAvm2Item::new(None, None, "a b"))],
    );
    assert_eq!(
        GraphItem::from(call.arena_copy()).get_result(),
        Some(EcmaValue::Str("a%20b".to_string()))
    );

    // Non-bundled GetLex name: not compile-time, no result.
    let call = bundled_call_item(
        "myProp",
        vec![GraphItem::from(IntegerValueAvm2Item::new(None, None, 1))],
    );
    assert!(!GraphItem::from(call.arena_copy()).is_compile_time());
    assert_eq!(GraphItem::from(call.arena_copy()).get_result(), None);
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "table of related conversion assertions"
)]
fn not_compile_time_value_semantics() {
    // Java EcmaScript conversions over NotCompileTime
    // (EcmaScript.java:40-117, :186-218, :507-550, :585-619).
    let nct = NotCompileTime::value();
    assert!(matches!(nct, EcmaValue::NotCompileTime(_)));
    assert_eq!(ecma_type_of(Some(&nct)), EcmaType::Object);
    assert_eq!(type_string(Some(&nct)), "object");
    assert!(nct.to_boolean());
    assert!(nct.to_number().is_nan());
    assert_eq!(nct.to_int32(), 0);
    assert_eq!(nct.to_string_value(), "not_compile_time");
    // toPrimitive else-branch -> Undefined.
    assert_eq!(to_primitive(&nct, "Number"), EcmaValue::Undefined);
    // Abstract equality: identity only.
    assert!(ecma_equals(&nct, &nct));
    assert!(!ecma_equals(&nct, &text("not_compile_time")));
    assert!(!ecma_equals(&nct, &EcmaValue::Number(0.0)));
    // Relational compare: NaN -> Undefined (None).
    assert_eq!(ecma_compare(&nct, &nct), None);
    // Singleton identity (Java INSTANCE).
    let again = NotCompileTime::value();
    assert!(
        matches!((&nct, &again), (EcmaValue::NotCompileTime(a), EcmaValue::NotCompileTime(b)) if Rc::ptr_eq(a, b))
    );
}
