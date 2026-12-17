// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-54 tests: PushFalseIfFalse and
//! Jumps trap removers.

use abc::structured::MethodBody;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::deobfuscation::get_set;
use ffdec_lib::flash::abc::avm2::deobfuscation::group_parts;
use ffdec_lib::flash::abc::avm2::deobfuscation::jumps;
use ffdec_lib::flash::abc::avm2::deobfuscation::push_false_if_false;
use ffdec_lib::flash::abc::avm2::deobfuscation::registers;
use ffdec_lib::flash::abc::avm2::deobfuscation::registers_old;
use ffdec_lib::flash::abc::avm2::deobfuscation::simple;
use ffdec_lib::flash::abc::avm2::deobfuscation::simple_old;
use ffdec_lib::flash::abc::avm2::deobfuscation::zero_jumps_null_pushes;

fn body(code: Vec<u8>) -> MethodBody {
    MethodBody {
        method: 0,
        max_stack: 2,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code,
        exceptions: vec![],
        traits: vec![],
    }
}

#[test]
fn push_false_iffalse_becomes_nop_jump() {
    // pushfalse (0x27); iffalse +5; returnvoid
    let mut method_body = body(vec![0x27, 0x12, 0x05, 0x00, 0x00, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 3, "{:?}", code.code.len());
    push_false_if_false::avm2_code_remove_traps(&mut code, &method_body);
    assert_eq!(
        code.code[0].definition.name, "nop",
        "{:?}",
        code.code[0].definition.name
    );
    assert_eq!(
        code.code[1].definition.name, "jump",
        "{:?}",
        code.code[1].definition.name
    );
    let _ = &mut method_body;
}

#[test]
fn jumps_thread_through_intermediate_jump() {
    // jump +0 (-> next); jump +0 (-> returnvoid);
    // returnvoid. After threading the first jump
    // targets the returnvoid directly.
    let mut method_body = body(vec![
        0x10, 0x00, 0x00, 0x00, // jump +0
        0x10, 0x00, 0x00, 0x00, // jump +0
        0x47, // returnvoid
    ]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 3);
    jumps::avm2_code_remove_traps(&mut code, &mut method_body);
    // Threading + dead-code removal collapse the
    // whole jump chain (Java outcome).
    assert_eq!(code.code.len(), 1, "{:?}", code.code.len());
    assert_eq!(code.code[0].definition.name, "returnvoid");
}

#[test]
fn zero_jumps_and_null_pushes_removed() {
    // pushnull (0x20); pop (0x29); jump +0;
    // returnvoid -> only returnvoid survives.
    let mut method_body = body(vec![0x20, 0x29, 0x10, 0x00, 0x00, 0x00, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 4);
    zero_jumps_null_pushes::avm2_code_remove_traps(&mut code, &mut method_body);
    assert_eq!(code.code.len(), 1, "{:?}", code.code.len());
    assert_eq!(code.code[0].definition.name, "returnvoid");
}

#[test]
fn get_set_same_register_becomes_pop() {
    // getlocal1 (0xD1); setlocal1 (0xD5);
    // returnvoid. The setlocal is a trap
    // (stack top is the getlocal result).
    let mut method_body = body(vec![0xD1, 0xD5, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    let abc = std::rc::Rc::new(abc::structured::Abc {
        minor: 16,
        major: 46,
        pool: abc::constant_pool::ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![abc::constant_pool::Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![abc::structured::Method {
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
    });
    get_set::avm2_code_remove_traps(&mut code, &mut method_body, &abc, -1, -1, false);
    assert_eq!(
        code.code[1].definition.name, "pop",
        "{:?}",
        code.code[1].definition.name
    );
}

#[test]
fn simple_old_folds_constant_branch() {
    // pushtrue; iftrue +0; returnvoid. The
    // constant branch folds away.
    let mut method_body = body(vec![0x26, 0x11, 0x00, 0x00, 0x00, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    let abc = std::rc::Rc::new(abc::structured::Abc {
        minor: 16,
        major: 46,
        pool: abc::constant_pool::ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![abc::constant_pool::Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![abc::structured::Method {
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
    });
    simple_old::avm2_code_remove_traps(&mut code, &mut method_body, &abc, -1, -1, false);
    assert!(
        code.code.iter().all(|ins| ins.definition.name != "iftrue"),
        "constant branch folded: {:?}",
        code.code
            .iter()
            .map(|ins| ins.definition.name)
            .collect::<Vec<_>>()
    );
}

#[test]
fn registers_old_substitutes_register_value() {
    // pushbyte 5; setlocal1; getlocal1; pop;
    // returnvoid -> register substitution
    // removes the setlocal/getlocal pair.
    let mut method_body = body(vec![0x24, 0x05, 0xD5, 0xD1, 0x29, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    let abc = std::rc::Rc::new(abc::structured::Abc {
        minor: 16,
        major: 46,
        pool: abc::constant_pool::ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![abc::constant_pool::Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![abc::structured::Method {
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
    });
    registers_old::avm2_code_remove_traps(&mut code, &mut method_body, &abc, -1, -1, false);
    assert!(
        code.code
            .iter()
            .all(|ins| ins.definition.name != "setlocal1" && ins.definition.name != "getlocal1"),
        "register substituted: {:?}",
        code.code
            .iter()
            .map(|ins| ins.definition.name)
            .collect::<Vec<_>>()
    );
}

#[test]
fn group_parts_merges_jump_blocks() {
    // FFDec ActionScript3DeobfuscatorTest.testGroupParts
    // (identical testGroupParts2): blocks reordered
    // 1,2,3,4 with jumps threaded away.
    // pushbyte 1; pop; jump A; B: pushbyte 3; pop;
    // jump C; A: pushbyte 2; pop; jump B; C: pushbyte 4; pop
    let mut method_body = body(vec![
        0x24, 0x01, 0x29, 0x10, 0x07, 0x00, 0x00, // 0: pushbyte1 pop jump+7 -> A(14)
        0x24, 0x03, 0x29, 0x10, 0x07, 0x00, 0x00, // 7: B: pushbyte3 pop jump+7 -> C(21)
        0x24, 0x02, 0x29, 0x10, 0xF2, 0xFF, 0xFF, // 14: A: pushbyte2 pop jump-14 -> B(7)
        0x24, 0x04, 0x29, 0x47, // 21: C: pushbyte4 pop returnvoid
    ]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 12);
    group_parts::avm2_code_remove_traps(&mut code, &mut method_body);
    let rendered: Vec<String> = code
        .code
        .iter()
        .map(|ins| {
            if ins.definition.name == "pushbyte" {
                format!("pushbyte {}", ins.operands[0])
            } else {
                ins.definition.name.to_string()
            }
        })
        .collect();
    assert_eq!(
        rendered,
        vec![
            "pushbyte 1",
            "pop",
            "pushbyte 2",
            "pop",
            "pushbyte 3",
            "pop",
            "pushbyte 4",
            "pop",
            "returnvoid",
        ]
    );
}

#[test]
fn simple_folds_constant_false_branch() {
    // pushfalse; iffalse L1; pushbyte 1; pop; jump L2;
    // L1: pushbyte 2; pop; L2: returnvoid
    let mut method_body = body(vec![
        0x27, // pushfalse
        0x12, 0x07, 0x00, 0x00, // iffalse +7 -> L1
        0x24, 0x01, 0x29, // pushbyte 1; pop
        0x10, 0x03, 0x00, 0x00, // jump +3 -> L2
        0x24, 0x02, 0x29, // L1: pushbyte 2; pop
        0x47, // L2: returnvoid
    ]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 8);
    let abc = std::rc::Rc::new(abc::structured::Abc {
        minor: 16,
        major: 46,
        pool: abc::constant_pool::ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![abc::constant_pool::Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![abc::structured::Method {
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
    });
    simple::avm2_code_remove_traps(&mut code, &mut method_body, &abc, 0, -1, true);
    let names: Vec<&str> = code.code.iter().map(|ins| ins.definition.name).collect();
    // The false branch folded to a jump, the dead
    // pushbyte-1 block is gone, and the trailing
    // ZeroJumpsNullPushes stage collapses the
    // remaining push/pop pairs.
    assert!(
        !code
            .code
            .iter()
            .any(|ins| ins.definition.name == "pushbyte" && ins.operands.first() == Some(&1)),
        "{names:?}"
    );
    assert_eq!(names, vec!["jump", "returnvoid"]);
}

#[test]
fn registers_inlines_single_assignment_branch() {
    // pushbyte 7; setlocal1; getlocal1; iffalse L1;
    // pushbyte 1; pop; jump L2; L1: pushbyte 2; pop; L2: returnvoid
    let mut method_body = body(vec![
        0x24, 0x07, // pushbyte 7
        0xD5, // setlocal1
        0xD1, // getlocal1
        0x12, 0x07, 0x00, 0x00, // iffalse +7 -> L1
        0x24, 0x01, 0x29, // pushbyte 1; pop
        0x10, 0x03, 0x00, 0x00, // jump +3 -> L2
        0x24, 0x02, 0x29, // L1: pushbyte 2; pop
        0x47, // L2: returnvoid
    ]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 10);
    let abc = std::rc::Rc::new(abc::structured::Abc {
        minor: 16,
        major: 46,
        pool: abc::constant_pool::ConstantPool {
            ints: vec![0],
            uints: vec![0],
            doubles: vec![0],
            decimals: None,
            strings: vec![Vec::new()],
            namespaces: vec![(0, 0)],
            ns_sets: vec![vec![0]],
            multinames: vec![abc::constant_pool::Multiname::QName { ns: 0, name: 0 }],
        },
        methods: vec![abc::structured::Method {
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
    });
    registers::avm2_code_remove_traps(&mut code, &mut method_body, &abc, 0, -1, true);
    let names: Vec<&str> = code.code.iter().map(|ins| ins.definition.name).collect();
    assert!(!names.contains(&"setlocal1"), "{names:?}");
    assert!(!names.contains(&"getlocal1"), "{names:?}");
    assert!(
        !code
            .code
            .iter()
            .any(|ins| ins.definition.name == "pushbyte" && ins.operands.first() == Some(&1)),
        "{names:?}"
    );
    assert!(names.contains(&"jump"), "{names:?}");
}

#[test]
fn plugin_proxy_chain_and_params() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ffdec_lib::flash::helpers::swf_decompiler_plugin::{
        SWFDecompilerListener, add_listener, clear_listeners, custom_parameters,
        fire_proxy_file_catched, set_custom_parameters,
    };

    struct SuffixListener(RefCell<Vec<u8>>);
    impl SWFDecompilerListener for SuffixListener {
        fn proxy_file_catched(&self, data: &[u8]) -> Option<Vec<u8>> {
            let mut out = data.to_vec();
            out.extend_from_slice(&self.0.borrow());
            Some(out)
        }
    }

    clear_listeners();
    assert_eq!(fire_proxy_file_catched(b"a"), None);
    add_listener(Rc::new(SuffixListener(RefCell::new(b"b".to_vec()))));
    add_listener(Rc::new(SuffixListener(RefCell::new(b"c".to_vec()))));
    // Java fireProxyFileCatched chains replacements.
    assert_eq!(fire_proxy_file_catched(b"a"), Some(b"abc".to_vec()));
    clear_listeners();
    assert_eq!(fire_proxy_file_catched(b"a"), None);

    set_custom_parameters(vec!["x".to_string(), "y".to_string()]);
    assert_eq!(custom_parameters(), vec!["x".to_string(), "y".to_string()]);
    set_custom_parameters(Vec::new());
}

#[test]
fn push_not_pop_collapses() {
    // pushbyte 1 (0x24 0x01); not (0x96); pop;
    // returnvoid -> only returnvoid survives.
    let mut method_body = body(vec![0x24, 0x01, 0x96, 0x29, 0x47]);
    let mut code = Avm2Code::from_code_bytes(&method_body.code, Some(&method_body));
    assert_eq!(code.code.len(), 4);
    zero_jumps_null_pushes::avm2_code_remove_traps(&mut code, &mut method_body);
    assert_eq!(code.code.len(), 1, "{:?}", code.code.len());
    assert_eq!(code.code[0].definition.name, "returnvoid");
}
