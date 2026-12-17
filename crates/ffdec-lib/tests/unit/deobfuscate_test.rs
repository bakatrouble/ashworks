// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-54 tests: PushFalseIfFalse and
//! Jumps trap removers.

use abc::structured::MethodBody;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::deobfuscation::jumps;
use ffdec_lib::flash::abc::avm2::deobfuscation::push_false_if_false;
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
