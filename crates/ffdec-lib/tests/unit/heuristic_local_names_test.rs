// SPDX-License-Identifier: LGPL-3.0-or-later
//!  tests: heuristic local variable
//! naming (engine rules + collisions on
//! synthetic bodies, flag-off invariance).

use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Exception, Method, MethodBody};
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::types::method_body::heuristic_local_names;
use ffdec_lib::flash::abc::types::method_body::heuristic_names::counter_name;

// Opcode bytes per the generated definition table.
const PUSHBYTE: u8 = 36;
const PUSHINT: u8 = 45;
const DUP: u8 = 42;
const CONSTRUCT: u8 = 66;
const RETURNVOID: u8 = 71;
const RETURNVALUE: u8 = 72;
const CONSTRUCTPROP: u8 = 74;
const NEWCATCH: u8 = 90;
const FINDPROPSTRICT: u8 = 93;
const GETLOCAL: u8 = 98;
const SETLOCAL: u8 = 99;
const GETPROPERTY: u8 = 102;
const COERCE: u8 = 128;
const ASTYPE: u8 = 134;
const INCLOCAL: u8 = 146;
const ADD: u8 = 160;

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

#[test]
fn counter_via_inclocal() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![
            PUSHBYTE, 0, SETLOCAL, 2, //
            PUSHBYTE, 0, SETLOCAL, 3, //
            INCLOCAL, 2, INCLOCAL, 3, RETURNVOID,
        ],
    );
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&2).map(String::as_str), Some("i"));
    assert_eq!(got.get(&3).map(String::as_str), Some("j"));
}

#[test]
fn counter_via_add_idiom() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![
            PUSHBYTE, 0, SETLOCAL, 2, //
            GETLOCAL, 2, PUSHBYTE, 1, ADD, SETLOCAL, 2, RETURNVOID,
        ],
    );
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&2).map(String::as_str), Some("i"));
}

#[test]
fn counter_via_pushint_zero() {
    let abc = fixture_abc();
    // pushint string index 10 is "0".
    let body = body(0, vec![PUSHINT, 10, SETLOCAL, 2, INCLOCAL, 2, RETURNVOID]);
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&2).map(String::as_str), Some("i"));
}

#[test]
fn counter_not_named_without_mutation() {
    let abc = fixture_abc();
    let body = body(0, vec![PUSHBYTE, 0, SETLOCAL, 2, RETURNVOID]);
    let got = names(&abc, &body, &HashMap::new());
    assert!(
        !got.contains_key(&2),
        "init-only register stays unnamed: {got:?}"
    );
}

#[test]
fn counter_sequence_wraps_after_z() {
    assert_eq!(counter_name(0), "i");
    assert_eq!(counter_name(2), "k");
    assert_eq!(counter_name(17), "z");
    assert_eq!(counter_name(18), "i2");
    let abc = fixture_abc();
    let mut code: Vec<u8> = Vec::new();
    for reg in 2..=20u8 {
        code.extend_from_slice(&[PUSHBYTE, 0, SETLOCAL, reg]);
    }
    for reg in 2..=20u8 {
        code.extend_from_slice(&[INCLOCAL, reg]);
    }
    code.push(RETURNVOID);
    let body = body(0, code);
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.len(), 19);
    assert_eq!(got.get(&2).map(String::as_str), Some("i"));
    assert_eq!(got.get(&19).map(String::as_str), Some("z"));
    assert_eq!(got.get(&20).map(String::as_str), Some("i2"));
}

#[test]
fn length_assignment_is_count() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![GETLOCAL, 1, GETPROPERTY, 2, SETLOCAL, 4, RETURNVOID],
    );
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&4).map(String::as_str), Some("count"));
}

#[test]
fn constructprop_type_names() {
    let abc = fixture_abc();
    // constructprop Sprite, 0 args; setlocal 3
    let got = {
        let body = body(0, vec![CONSTRUCTPROP, 1, 0, SETLOCAL, 3, RETURNVOID]);
        names(&abc, &body, &HashMap::new())
    };
    assert_eq!(got.get(&3).map(String::as_str), Some("sprite"));
    // constructprop Box (generic fallback); setlocal 3
    let got = {
        let body = body(0, vec![CONSTRUCTPROP, 6, 0, SETLOCAL, 3, RETURNVOID]);
        names(&abc, &body, &HashMap::new())
    };
    assert_eq!(got.get(&3).map(String::as_str), Some("box"));
}

#[test]
fn construct_via_findpropstrict() {
    let abc = fixture_abc();
    let body = body(
        0,
        vec![FINDPROPSTRICT, 1, CONSTRUCT, 0, SETLOCAL, 3, RETURNVOID],
    );
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&3).map(String::as_str), Some("sprite"));
}

#[test]
fn constructprop_dup_skip() {
    let abc = fixture_abc();
    let body = body(0, vec![CONSTRUCTPROP, 1, 0, DUP, SETLOCAL, 3, RETURNVOID]);
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&3).map(String::as_str), Some("sprite"));
}

#[test]
fn coerce_and_astype_type_names() {
    let abc = fixture_abc();
    // coerce Function -> table "func" (never the keyword).
    let got = {
        let body = body(0, vec![COERCE, 5, SETLOCAL, 3, RETURNVOID]);
        names(&abc, &body, &HashMap::new())
    };
    assert_eq!(got.get(&3).map(String::as_str), Some("func"));
    // astype String -> table "text".
    let got = {
        let body = body(0, vec![ASTYPE, 8, SETLOCAL, 3, RETURNVOID]);
        names(&abc, &body, &HashMap::new())
    };
    assert_eq!(got.get(&3).map(String::as_str), Some("text"));
}

#[test]
fn newcatch_type_names() {
    let abc = fixture_abc();
    let mut body = body(0, vec![NEWCATCH, 0, SETLOCAL, 3, RETURNVOID]);
    body.exceptions = vec![Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 0,
        type_name: 9,
        variable_name: 0,
    }];
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&3).map(String::as_str), Some("error"));
}

#[test]
fn engine_is_deterministic() {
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
            CONSTRUCTPROP,
            1,
            0,
            SETLOCAL,
            3,
            RETURNVOID,
        ],
    );
    let first = names(&abc, &body, &HashMap::new());
    let second = names(&abc, &body, &HashMap::new());
    assert_eq!(first, second);
}

#[test]
fn returned_var_is_result() {
    let abc = fixture_abc();
    // getlocal 3; returnvalue (call-result temp shape).
    let body = body(0, vec![GETLOCAL, 3, RETURNVALUE]);
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&3).map(String::as_str), Some("result"));
}

#[test]
fn result_collision_suffixes() {
    let abc = fixture_abc();
    let body = body(0, vec![GETLOCAL, 3, RETURNVALUE]);
    let mut existing = HashMap::new();
    existing.insert(1, "result".to_string());
    let got = names(&abc, &body, &existing);
    assert_eq!(got.get(&3).map(String::as_str), Some("result2"));
}

#[test]
fn type_evidence_beats_result() {
    let abc = fixture_abc();
    // constructprop Sprite; setlocal 3; getlocal 3; returnvalue
    let body = body(
        0,
        vec![CONSTRUCTPROP, 1, 0, SETLOCAL, 3, GETLOCAL, 3, RETURNVALUE],
    );
    let got = names(&abc, &body, &HashMap::new());
    assert_eq!(got.get(&3).map(String::as_str), Some("sprite"));
}
