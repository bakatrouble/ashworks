// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6d-1 tests: AVM2Code core (offsets, bytes,
//! important offsets, debug names/lines, operand bug).

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;

use crate::avm2_property_fixture::make_abc;

fn ins(address: i64, code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(address, code, operands)
}

fn three_nops() -> Avm2Code {
    let mut code = Avm2Code::new();
    for _ in 0..3 {
        code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    }
    code.mark_offsets();
    code
}

#[test]
fn mark_offsets_and_address_conversion() {
    let code = three_nops();
    assert_eq!(code.pos2adr(0), 0);
    assert_eq!(code.pos2adr(2), 2);
    assert_eq!(code.pos2adr(3), 3);
    assert_eq!(code.get_end_offset(), 3);
    assert_eq!(code.adr2pos(1).unwrap(), 1);
    assert_eq!(code.adr2pos(3).unwrap(), 3);
    assert_eq!(code.adr2pos_no_ex(1), 1);

    let err = code.adr2pos(99).unwrap_err();
    assert_eq!(err.line, -1);
    assert!(
        err.message.contains("Invalid jump to ofs0063"),
        "{}",
        err.message
    );
    assert!(err.message.contains("on line -1"));

    assert!(code.adr2ins(2).unwrap().is_some());
    assert!(code.adr2ins(3).unwrap().is_none());
    assert_eq!(code.get_bytes().len(), 3);
}

#[test]
fn adr2pos_nearest_insertion() {
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::Jump, vec![0]));
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.mark_offsets();
    // addresses: jump at 0 (4 bytes), nop at 4
    assert_eq!(code.pos2adr(1), 4);
    assert_eq!(code.adr2pos_no_ex(2), -2);
    assert_eq!(code.adr2pos_nearest(2, true).unwrap(), 1);
    assert!(code.adr2pos_nearest(2, false).is_err());
}

#[test]
fn set_instruction_operand_upstream_indexing() {
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.code.push(ins(1, avm2_instructions::Nop, Vec::new()));
    code.code
        .push(ins(2, avm2_instructions::GetLocal, vec![10, 20, 30]));
    // Java bug: operands[ip] is written, not operands[operandIndex].
    code.set_instruction_operand(2, 0, 99);
    assert_eq!(code.code[2].operands, vec![10, 20, 99]);
}

#[test]
fn important_offsets_include_exceptions_and_jumps() {
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::Jump, vec![1]));
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let body = abc::structured::MethodBody {
        method: 0,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![abc::structured::Exception {
            from_offset: 0,
            to_offset: 5,
            target_offset: 5,
            type_name: 0,
            variable_name: 0,
        }],
        traits: Vec::new(),
    };
    let offsets = code.get_important_offsets(Some(&body), true);
    assert!(offsets.contains(&0));
    assert!(offsets.contains(&5));
    // Jump target offset (4 + 1) is an instruction offset.
    assert!(offsets.contains(&5));
}

#[test]
fn local_reg_names_from_debug() {
    let abc_rc = Rc::new(make_abc());
    let mut code = Avm2Code::new();
    // debug local: type 1, name string 5 ("bar"), register slot 2 -> reg 3
    code.code
        .push(ins(0, avm2_instructions::Debug, vec![1, 5, 2]));
    // reserved name "_loc0_" via string... fixture has no such string;
    // a conflicting second name for different reg makes the map empty:
    code.code
        .push(ins(1, avm2_instructions::Debug, vec![1, 5, 7]));
    let names = code.get_local_reg_names_from_debug(&abc_rc, 8);
    assert!(names.is_empty());

    let mut code2 = Avm2Code::new();
    code2
        .code
        .push(ins(0, avm2_instructions::Debug, vec![1, 5, 2]));
    let names2 = code2.get_local_reg_names_from_debug(&abc_rc, 8);
    let expected: HashMap<i32, String> = [(3, "bar".to_string())].into_iter().collect();
    assert_eq!(names2, expected);
}

#[test]
fn calculate_debug_file_line_basic_and_jump() {
    let abc_rc = Rc::new(make_abc());
    let mut code = Avm2Code::new();
    code.code
        .push(ins(0, avm2_instructions::DebugFile, vec![1]));
    code.code
        .push(ins(0, avm2_instructions::DebugLine, vec![7]));
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    code.calculate_debug_file_line(&abc_rc);
    assert_eq!(code.code[2].get_line(), 7);
    assert_eq!(code.code[2].get_file(), "myProp");

    // Jump skips the second debugline inline window.
    let mut code = Avm2Code::new();
    code.code
        .push(ins(0, avm2_instructions::DebugLine, vec![3]));
    code.code.push(ins(0, avm2_instructions::Jump, vec![2]));
    code.code
        .push(ins(0, avm2_instructions::DebugLine, vec![9]));
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    code.calculate_debug_file_line(&abc_rc);
    // positions: 0 debugline(1B), 1 jump(off=2, 4B) -> target addr 1+4+2=7,
    // 2 debugline at 5, 3 nop at 6... jump target 7 is returnvoid.
    assert_eq!(code.code[0].get_line(), 3);
    assert_eq!(code.code[2].get_line(), 0);
}

#[test]
fn ip_through_jump_and_debug_line() {
    let mut code = Avm2Code::new();
    code.code
        .push(ins(0, avm2_instructions::DebugLine, vec![1]));
    code.code.push(ins(0, avm2_instructions::Jump, vec![2]));
    code.code
        .push(ins(0, avm2_instructions::DebugLine, vec![2]));
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.mark_offsets();
    // debugline at 0 (2B), jump at 2 (4B) target = 2+4+2=8,
    // debugline2 at 6 (2B), nop at 8 -> ip 3.
    assert_eq!(code.get_ip_through_jump_and_debug_line(0).unwrap(), 3);
    assert_eq!(code.get_addr_through_jump_and_debug_line(0).unwrap(), 8);
}
