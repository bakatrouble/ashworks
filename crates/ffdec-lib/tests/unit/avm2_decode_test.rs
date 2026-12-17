// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-5 tests: `AVM2Code` ABC decode ctor
//! (reachable walk, jump tails, lookupswitch).

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions as op;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;

fn codes(code: &Avm2Code) -> Vec<i32> {
    code.code.iter().map(|ins| ins.definition.code).collect()
}

#[test]
fn decode_straight_line() {
    let bytes = [
        u8::try_from(op::PushByte).unwrap_or(0),
        5,
        u8::try_from(op::SetLocal1).unwrap_or(0),
        u8::try_from(op::ReturnVoid).unwrap_or(0),
    ];
    let code = Avm2Code::from_code_bytes(&bytes, None);
    assert_eq!(
        codes(&code),
        vec![op::PushByte, op::SetLocal1, op::ReturnVoid]
    );
    assert_eq!(code.code[0].operands, vec![5]);
    assert_eq!(code.code[0].get_address(), 0);
    assert_eq!(code.code[1].get_address(), 2);
    assert_eq!(code.code[2].get_address(), 3);
}

#[test]
fn decode_jump_skips_but_decodes_tail() {
    // jump +2 (to returnvoid at 6); pushbyte at 4 is
    // the unreachable tail (decoded with jumps off).
    let bytes = [
        u8::try_from(op::Jump).unwrap_or(0),
        2,
        0,
        0,
        u8::try_from(op::PushByte).unwrap_or(0),
        9,
        u8::try_from(op::ReturnVoid).unwrap_or(0),
    ];
    let code = Avm2Code::from_code_bytes(&bytes, None);
    assert_eq!(codes(&code), vec![op::Jump, op::PushByte, op::ReturnVoid]);
    assert_eq!(code.code[0].operands, vec![2]);
    assert_eq!(code.code[1].operands, vec![9]);
}

#[test]
fn decode_lookup_switch() {
    // pushbyte 1; lookupswitch (default +11, 1 case +11)
    let mut bytes = vec![
        u8::try_from(op::PushByte).unwrap_or(0),
        1,
        u8::try_from(op::LookupSwitch).unwrap_or(0),
    ];
    bytes.extend_from_slice(&11i32.to_le_bytes()[..3]); // default offset
    bytes.push(1); // case_count u30
    bytes.extend_from_slice(&11i32.to_le_bytes()[..3]); // case 0
    bytes.extend_from_slice(&11i32.to_le_bytes()[..3]); // case 1 (count+1 entries? Java reads count+1)
    bytes.push(u8::try_from(op::ReturnVoid).unwrap_or(0));
    let code = Avm2Code::from_code_bytes(&bytes, None);
    assert_eq!(
        codes(&code),
        vec![op::PushByte, op::LookupSwitch, op::ReturnVoid]
    );
    assert_eq!(code.code[1].operands, vec![11, 1, 11, 11]);
}

#[test]
fn decode_unknown_opcode_is_one_byte() {
    let bytes = [0xff, u8::try_from(op::ReturnVoid).unwrap_or(0)];
    let code = Avm2Code::from_code_bytes(&bytes, None);
    // UnknownIns definitions are non-null upstream: the
    // byte decodes as a 1-byte unknown instruction.
    assert_eq!(codes(&code), vec![0xff, op::ReturnVoid]);
}
