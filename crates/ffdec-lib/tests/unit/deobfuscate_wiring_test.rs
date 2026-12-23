// SPDX-License-Identifier: LGPL-3.0-or-later
//!  wiring tests: `convert_method_body`
//! level dispatch (flag-off identical to the
//! PushFalseIfFalse-only path, dead-code and
//! traps levels active), the `makePush` pool
//! index fix (dummy-inclusive vecs), the
//! RegistersOld reassignment guard, the Jumps
//! try-exit guard, and the AS1/2 XFL script
//! mode threading.

use ffdec_lib::flash::abc::types::method_body::ConvertMethodBodyInputs;
use std::rc::Rc;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::{Abc, Exception, Method, MethodBody};

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use ffdec_lib::flash::abc::avm2::deobfuscation::jumps;
use ffdec_lib::flash::abc::avm2::deobfuscation::register_search;
use ffdec_lib::flash::abc::avm2::deobfuscation::simple_walk::make_push;
use ffdec_lib::flash::abc::avm2::model::double_value_avm2_item::DoubleValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use ffdec_lib::flash::abc::types::method_body::convert_method_body;
use ffdec_lib::flash::xfl::converter::script::actions_to_script;
use ffdec_lib::graph::item_arena::alloc_current;

fn fixture_abc() -> Rc<Abc> {
    let pool = ConstantPool {
        ints: vec![0, 100_000, 2000],
        uints: vec![0],
        doubles: vec![0, f64::to_bits(1.5), f64::to_bits(2.5)],
        decimals: None,
        strings: vec![b"".to_vec(), b"aa".to_vec(), b"bb".to_vec()],
        namespaces: vec![(0, 0)],
        ns_sets: vec![vec![0]],
        multinames: vec![
            Multiname::QName { ns: 0, name: 0 },
            Multiname::QName { ns: 0, name: 1 },
        ],
    };
    Rc::new(Abc {
        minor: 16,
        major: 46,
        pool,
        methods: vec![Method {
            return_type: 0,
            params: vec![],
            name: 0,
            flags: 0,
            optional: vec![],
            param_names: vec![],
        }],
        metadata: vec![],
        instances: vec![],
        classes: vec![],
        scripts: vec![],
        bodies: vec![],
    })
}

fn body(code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack: 4,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

#[test]
fn cli_level_names() {
    assert_eq!(
        DeobfuscationLevel::from_cli_name("remove-dead-code"),
        Some(DeobfuscationLevel::RemoveDeadCode)
    );
    assert_eq!(
        DeobfuscationLevel::from_cli_name("remove-traps"),
        Some(DeobfuscationLevel::RemoveTraps)
    );
    assert_eq!(DeobfuscationLevel::from_cli_name("bogus"), None);
    assert_eq!(DeobfuscationLevel::from_cli_name(""), None);
}

#[test]
fn convert_level_none_keeps_dead_push_dead_code_removes() {
    let abc = fixture_abc();
    // jump +2 (-> returnvoid at 6); pushbyte 7; returnvoid
    let method_body = body(vec![0x10, 0x02, 0x00, 0x00, 0x24, 0x07, 0x47]);
    let (_c, code, _w) = convert_method_body(&ConvertMethodBodyInputs {
        abc: &abc,
        body: &method_body,
        path: "",
        level: None,
        script_index: -1,
        class_index: -1,
        is_static: false,
        trait_: None,
    });
    assert!(
        code.code
            .iter()
            .any(|ins| ins.definition.name == "pushbyte"),
        "flag-off keeps the unreachable pushbyte: {:?}",
        code.code
            .iter()
            .map(|i| i.definition.name)
            .collect::<Vec<_>>()
    );
    let (_c, code, _w) = convert_method_body(&ConvertMethodBodyInputs {
        abc: &abc,
        body: &method_body,
        path: "",
        level: Some(DeobfuscationLevel::RemoveDeadCode),
        script_index: -1,
        class_index: -1,
        is_static: false,
        trait_: None,
    });
    assert!(
        !code
            .code
            .iter()
            .any(|ins| ins.definition.name == "pushbyte"),
        "remove-dead-code drops the unreachable pushbyte: {:?}",
        code.code
            .iter()
            .map(|i| i.definition.name)
            .collect::<Vec<_>>()
    );
}

#[test]
fn convert_level_traps_threads_zero_jump_none_keeps() {
    let abc = fixture_abc();
    // jump +0; returnvoid
    let method_body = body(vec![0x10, 0x00, 0x00, 0x00, 0x47]);
    let (_c, code, _w) = convert_method_body(&ConvertMethodBodyInputs {
        abc: &abc,
        body: &method_body,
        path: "",
        level: None,
        script_index: -1,
        class_index: -1,
        is_static: false,
        trait_: None,
    });
    assert_eq!(code.code.len(), 2, "flag-off keeps the zero jump");
    let (_c, code, _w) = convert_method_body(&ConvertMethodBodyInputs {
        abc: &abc,
        body: &method_body,
        path: "",
        level: Some(DeobfuscationLevel::RemoveTraps),
        script_index: -1,
        class_index: -1,
        is_static: false,
        trait_: None,
    });
    assert_eq!(
        code.code.len(),
        1,
        "remove-traps collapses the zero jump: {:?}",
        code.code
            .iter()
            .map(|i| i.definition.name)
            .collect::<Vec<_>>()
    );
    assert_eq!(code.code[0].definition.name, "returnvoid");
}

#[test]
fn make_push_uses_dummy_inclusive_pool_index() {
    let abc = fixture_abc();
    // ints vec![0, 100000, 2000]: 100000 (> pushshort range) is pool index 1.
    let ins = make_push(
        &abc,
        alloc_current(Box::new(IntegerValueAvm2Item::new(None, None, 100_000))),
    )
    .expect("pushint for pooled int");
    assert_eq!(ins.definition.name, "pushint");
    assert_eq!(ins.operands, vec![1], "operand is the 1-based pool index");
    // doubles vec![0, 1.5, 2.5]: 2.5 is pool index 2.
    let ins = make_push(
        &abc,
        alloc_current(Box::new(DoubleValueAvm2Item::new(None, None, 2.5))),
    )
    .expect("pushdouble for pooled double");
    assert_eq!(ins.definition.name, "pushdouble");
    assert_eq!(ins.operands, vec![2]);
    // strings vec!["", "aa", "bb"]: "bb" is pool index 2.
    let ins = make_push(
        &abc,
        alloc_current(Box::new(StringAvm2Item::new(None, None, "bb".to_string()))),
    )
    .expect("pushstring for pooled string");
    assert_eq!(ins.definition.name, "pushstring");
    assert_eq!(ins.operands, vec![2]);
}

#[test]
fn register_search_does_not_substitute_across_reassignment() {
    let abc = fixture_abc();
    // pushbyte 0; setlocal1; pushbyte 7; setlocal1; getlocal1; pop; returnvoid
    let mut method_body = body(vec![0x24, 0x00, 0xD5, 0x24, 0x07, 0xD5, 0xD1, 0x29, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    register_search::avm2_code_remove_traps(&mut code, &mut method_body, &abc, 0, -1, false);
    assert!(
        code.code
            .iter()
            .any(|ins| ins.definition.name == "getlocal1"),
        "getlocal1 after reassignment must not be replaced by the first \
         assignment's pushbyte 0: {:?}",
        code.code
            .iter()
            .map(|i| (i.definition.name, i.operands.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn jumps_does_not_thread_try_exit_jump() {
    // Layout:
    //   @0 iffalse +3 -> @7
    //   @4 pushbyte 1
    //   @6 pop
    //   @7 jump +4 -> @15
    //   @11 pushbyte 2
    //   @13 pop
    //   @14 nop
    //   @15 returnvoid
    // The exception's to_offset is the iffalse's
    // address (0): threading it (@0 -> @15) is
    // skipped by the guard (the @11
    // block is genuinely dead here and is removed
    // either way; the iffalse operand stays +3
    // only under the guard, unguarded it is +11).
    let mut method_body = body(vec![
        0x11, 0x03, 0x00, 0x00, // @0 iffalse +3
        0x24, 0x01, // @4 pushbyte 1
        0x29, // @6 pop
        0x10, 0x04, 0x00, 0x00, // @7 jump +4
        0x24, 0x02, // @11 pushbyte 2
        0x29, // @13 pop
        0x02, // @14 nop
        0x47, // @15 returnvoid
    ]);
    method_body.exceptions = vec![Exception {
        from_offset: 0,
        to_offset: 0,
        target_offset: 15,
        type_name: 0,
        variable_name: 0,
    }];
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 8, "fixture instruction count");
    jumps::avm2_code_remove_traps(&mut code, &mut method_body);
    assert_eq!(code.code[0].operands, vec![3], "iffalse keeps its target");
}

#[test]
fn xfl_actions_to_script_mode_threads_deobfuscation() {
    // Push true; If -> Push "live"; Push "dead"; Trace; Push "live"; Trace; End.
    let bytes: Vec<u8> = vec![
        0x96, 0x02, 0x00, 0x05, 0x01, 0x9D, 0x02, 0x00, 0x0A, 0x00, 0x96, 0x06, 0x00, 0x00, b'd',
        b'e', b'a', b'd', 0x00, 0x26, 0x96, 0x06, 0x00, 0x00, b'l', b'i', b'v', b'e', 0x00, 0x26,
        0x00,
    ];
    let off = actions_to_script(&bytes, 5, false, false, "-", 0).expect("mode 0 converts");
    assert!(off.contains("dead"), "flag-off keeps dead push: {off}");
    let on = actions_to_script(&bytes, 5, false, false, "-", 1).expect("mode 1 converts");
    assert!(!on.contains("dead"), "mode 1 prunes dead push: {on}");
    assert!(on.contains("live"), "mode 1 keeps live push: {on}");
}
