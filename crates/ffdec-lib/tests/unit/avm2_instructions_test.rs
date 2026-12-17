// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6b tests: generated instruction-definition table
//! (spot checks against the Java table + in-tree abc operand
//! layouts), instruction-set preference building, and
//! `Avm2Instruction` byte length / branch classification.

use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::generated::definition_table::{
    ALL_INSTRUCTION_SET, DAT_MULTINAME_INDEX, DAT_OFFSET, OPT_S24, OPT_U30,
};
use ffdec_lib::flash::abc::avm2::instructions::instruction_set_at;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;

#[test]
fn instruction_set_spot_checks() {
    let jump = instruction_set_at(0x10).expect("jump defined");
    assert_eq!(jump.name, "jump");
    assert_eq!(jump.operands, &[DAT_OFFSET]);
    assert_eq!(jump.operands[0] & 0xff00, OPT_S24);

    let getproperty = instruction_set_at(0x66).expect("getproperty defined");
    assert_eq!(getproperty.name, "getproperty");
    assert_eq!(getproperty.operands, &[DAT_MULTINAME_INDEX]);
    assert_eq!(getproperty.operands[0] & 0xff00, OPT_U30);
    assert!(getproperty.dynamic_stack, "getproperty counts are dynamic");

    let add = instruction_set_at(0xa0).expect("add defined");
    assert_eq!(add.name, "add");
    assert_eq!(add.stack_pop, 2);
    assert_eq!(add.stack_push, 1);
    assert!(add.can_throw);

    // Null slot 0x00 becomes the unknown fallback.
    let unknown = instruction_set_at(0x00).expect("unknown fallback");
    assert_eq!(unknown.name, "instruction_0");

    // Table has the full 257 allInstructionSet entries.
    assert_eq!(ALL_INSTRUCTION_SET.len(), 257);
    let defined = ALL_INSTRUCTION_SET
        .iter()
        .filter(|slot| slot.is_some())
        .count();
    assert_eq!(defined, 208);
}

#[test]
fn avm2_instruction_bytes_and_classification() {
    let jump = Avm2Instruction::new_with_code(0x100, 0x10, vec![-4]);
    assert!(jump.is_jump());
    assert!(jump.is_branch());
    assert!(!jump.is_exit());
    // jump + S24 operand = 4 bytes; target = addr + 4 + (-4).
    assert_eq!(jump.get_bytes_length(), 4);
    assert_eq!(jump.get_target_address(), 0x100);
    assert_eq!(jump.get_bytes(), vec![0x10, 0xfc, 0xff, 0xff]);

    let ret = Avm2Instruction::new_with_code(0, 0x48, vec![]);
    assert!(ret.is_exit());
    assert!(!ret.is_jump());

    let lookup = Avm2Instruction::new_with_code(0x200, 0x1b, vec![10, 3, 20, 30]);
    assert!(lookup.is_branch());
    // 1 + S24 base + U30 count(3) + 2 case S24 = 1+3+1+6 = 11
    assert_eq!(lookup.get_bytes_length(), 11);
}
