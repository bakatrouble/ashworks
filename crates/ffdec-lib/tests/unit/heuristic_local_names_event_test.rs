// SPDX-License-Identifier: LGPL-3.0-or-later
//!  tests (part 2): heuristic naming
//! collisions, Event parameters, preserved
//! names, and flag-off byte invariance.

use ffdec_lib::flash::abc::types::method_body::write::ToSourceMethodBodyWithHeuristicInputs;
use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Method, MethodBody};
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_lib::flash::abc::types::method_body::heuristic_names::type_base_name;
use ffdec_lib::flash::abc::types::method_body::{
    decompile_method_to_as3, heuristic_local_names, to_source_method_body_with_heuristic,
};

// Opcode bytes per the generated definition table.
const PUSHBYTE: u8 = 36;
const CONSTRUCT: u8 = 66;
const RETURNVOID: u8 = 71;
const CONSTRUCTPROP: u8 = 74;
const FINDPROPSTRICT: u8 = 93;
const GETLOCAL: u8 = 98;
const SETLOCAL: u8 = 99;
const GETPROPERTY: u8 = 102;
const INCLOCAL: u8 = 146;

fn fixture_abc() -> Rc<Abc> {
    let strings: Vec<Vec<u8>> = [
        "",
        "p1",
        "Sprite",
        "length",
        "MouseEvent",
        "evt",
        "count",
        "i",
        "Function",
        "Box",
        "0",
        "1",
        "String",
        "Error",
        "URLRequest",
        "XML",
    ]
    .iter()
    .map(|s| s.as_bytes().to_vec())
    .collect();
    let multinames: Vec<Multiname> = [
        (0, 0),
        (0, 2),
        (0, 3),
        (0, 4),
        (0, 5),
        (0, 8),
        (0, 9),
        (0, 6),
        (0, 12),
        (0, 13),
        (0, 14),
        (0, 15),
    ]
    .iter()
    .map(|&(ns, name)| Multiname::QName { ns, name })
    .collect();
    let pool = ConstantPool {
        ints: vec![0],
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings,
        namespaces: vec![(0, 0)],
        ns_sets: vec![vec![0]],
        multinames,
    };
    let method = |params: Vec<u32>, flags: u8, param_names: Vec<u32>| Method {
        return_type: 0,
        params,
        name: 0,
        flags,
        optional: vec![],
        param_names,
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![
            method(vec![], 0, vec![]),
            // 1: MouseEvent param, no param names (synthetic param1).
            method(vec![3], 0, vec![]),
            // 2: Sprite param with ABC param name "evt".
            method(vec![1], 0x80, vec![4]),
        ],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

fn body(method: u32, code: Vec<u8>) -> MethodBody {
    MethodBody {
        method,
        max_stack: 4,
        max_locals: 24,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

fn names(
    abc: &Rc<Abc>,
    body: &MethodBody,
    existing: &HashMap<i32, String>,
) -> HashMap<i32, String> {
    let code = Avm2Code::from_code_bytes(&body.code, Some(body));
    heuristic_local_names(abc, body, &code, existing)
}

fn existing(pairs: &[(i32, &str)]) -> HashMap<i32, String> {
    pairs
        .iter()
        .map(|&(reg, name)| (reg, name.to_string()))
        .collect()
}

#[test]
fn counter_collision_with_existing_param_i() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![
            PUSHBYTE, 0, SETLOCAL, 2, //
            PUSHBYTE, 0, SETLOCAL, 3, //
            INCLOCAL, 2, INCLOCAL, 3, RETURNVOID,
        ],
    );
    let got = names(&abc, &body, &existing(&[(1, "i")]));
    assert_eq!(got.get(&2).map(String::as_str), Some("i2"));
    assert_eq!(got.get(&3).map(String::as_str), Some("j"));
    assert!(!got.contains_key(&1), "existing param name preserved");
}

#[test]
fn length_collision_and_reuse_suffix() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![
            GETLOCAL,
            1,
            GETPROPERTY,
            2,
            SETLOCAL,
            4, //
            GETLOCAL,
            1,
            GETPROPERTY,
            2,
            SETLOCAL,
            5,
            RETURNVOID,
        ],
    );
    let got = names(&abc, &body, &existing(&[(1, "count")]));
    assert_eq!(got.get(&4).map(String::as_str), Some("count2"));
    assert_eq!(got.get(&5).map(String::as_str), Some("count3"));
}

#[test]
fn event_param_replaces_synthetic_param1() {
    let abc = fixture_abc();
    let body = body(1, vec![RETURNVOID]);
    let got = names(&abc, &body, &existing(&[(1, "param1")]));
    assert_eq!(got.get(&1).map(String::as_str), Some("event"));
}

#[test]
fn event_param_abc_name_preserved() {
    let abc = fixture_abc();
    let body = body(1, vec![RETURNVOID]);
    let got = names(&abc, &body, &existing(&[(1, "evt")]));
    assert!(!got.contains_key(&1), "ABC param name preserved: {got:?}");
}

#[test]
fn event_name_collision_suffixes() {
    let abc = fixture_abc();
    let body = body(1, vec![RETURNVOID]);
    let got = names(&abc, &body, &existing(&[(1, "param1"), (2, "event")]));
    assert_eq!(got.get(&1).map(String::as_str), Some("event2"));
}

#[test]
fn non_event_param_not_renamed() {
    let abc = fixture_abc();
    let body = body(2, vec![RETURNVOID]);
    let got = names(&abc, &body, &existing(&[(1, "param1")]));
    assert!(
        !got.contains_key(&1),
        "Sprite param keeps placeholder: {got:?}"
    );
}

#[test]
fn existing_named_local_preserved() {
    let abc = fixture_abc();
    let body = body(0, vec![CONSTRUCTPROP, 1, 0, SETLOCAL, 3, RETURNVOID]);
    let got = names(&abc, &body, &existing(&[(3, "mySprite")]));
    assert!(got.is_empty(), "ABC/debug-named local untouched: {got:?}");
}

#[test]
fn register_zero_never_named() {
    let abc = fixture_abc();
    let body = body(0, vec![CONSTRUCTPROP, 1, 0, SETLOCAL, 0, RETURNVOID]);
    let got = names(&abc, &body, &HashMap::new());
    assert!(got.is_empty(), "register 0 is this: {got:?}");
}

#[test]
fn counter_beats_length_priority() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![
            PUSHBYTE,
            0,
            SETLOCAL,
            2,
            INCLOCAL,
            2, //
            GETLOCAL,
            2,
            GETPROPERTY,
            2,
            SETLOCAL,
            2,
            RETURNVOID,
        ],
    );
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&2).map(String::as_str), Some("i"));
}

#[test]
fn type_base_name_rules() {
    assert_eq!(type_base_name("Sprite").as_deref(), Some("sprite"));
    assert_eq!(
        type_base_name("flash.display::Sprite").as_deref(),
        Some("sprite")
    );
    assert_eq!(
        type_base_name("flash.events.MouseEvent").as_deref(),
        Some("mouseEvent")
    );
    assert_eq!(type_base_name("XML").as_deref(), Some("xml"));
    assert_eq!(type_base_name("URLRequest").as_deref(), Some("urlRequest"));
    assert_eq!(type_base_name("BitmapData").as_deref(), Some("bitmapData"));
    assert_eq!(type_base_name("Box").as_deref(), Some("box"));
    assert_eq!(type_base_name("Function").as_deref(), Some("func"));
    assert_eq!(type_base_name("String").as_deref(), Some("text"));
    assert_eq!(type_base_name(""), None);
    assert_eq!(type_base_name("9Bad"), None);
}

#[test]
fn to_source_flag_off_is_byte_identical() {
    let abc = fixture_abc();
    let index = AbcIndexing::with_abcs(None, std::slice::from_ref(&abc));
    let body = body(
        0,
        vec![
            PUSHBYTE,
            0,
            SETLOCAL,
            2,
            INCLOCAL,
            2, //
            FINDPROPSTRICT,
            1,
            CONSTRUCT,
            0,
            SETLOCAL,
            3,
            RETURNVOID,
        ],
    );
    let off = decompile_method_to_as3(&abc, &index, &body, 10, 0, -1, &[]);
    let off_explicit =
        to_source_method_body_with_heuristic(&ToSourceMethodBodyWithHeuristicInputs {
            abc: &abc,
            abc_index: &index,
            body: &body,
            swf_version: 10,
            script_index: 0,
            class_index: -1,
            call_stack: &[],
            heuristic_local_names: false,
        });
    assert_eq!(off, off_explicit, "flag off must not change output");
    assert!(
        off.contains("_loc2_"),
        "off keeps synthetic counter: {off:?}"
    );
    assert!(off.contains("_loc3_"), "off keeps synthetic local: {off:?}");

    let on = to_source_method_body_with_heuristic(&ToSourceMethodBodyWithHeuristicInputs {
        abc: &abc,
        abc_index: &index,
        body: &body,
        swf_version: 10,
        script_index: 0,
        class_index: -1,
        call_stack: &[],
        heuristic_local_names: true,
    });
    assert!(!on.contains("_loc2_"), "on renames counter: {on:?}");
    assert!(
        !on.contains("_loc3_"),
        "on renames constructed local: {on:?}"
    );
    assert!(on.contains("sprite"), "on uses type name: {on:?}");
}
