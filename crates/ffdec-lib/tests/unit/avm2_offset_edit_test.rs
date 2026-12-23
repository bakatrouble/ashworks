// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2Code offset editing
//! (byte-count updates, insert/remove/replace,
//! batch removal, fixJumps, dead-code removal,
//! reachability helpers).

use ffdec_lib::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSourceInputs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2CodeDupExt;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph_source::Avm2GraphSource;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;
use ffdec_lib::helpers::reference::Reference;

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::graph::fast_hasher::fast_hash_map;

fn ins(address: i64, code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(address, code, operands)
}

fn marked(items: Vec<Avm2Instruction>) -> Avm2Code {
    let mut code = Avm2Code::new();
    code.code = items;
    code.mark_offsets();
    code
}

fn addrs(code: &Avm2Code) -> Vec<i64> {
    code.code.iter().map(GraphSourceItem::get_address).collect()
}

fn codes(code: &Avm2Code) -> Vec<i32> {
    code.code.iter().map(|ins| ins.definition.code).collect()
}

fn empty_body() -> ash_abc_core::structured::MethodBody {
    ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: Vec::new(),
    }
}

fn jump_target(code: &Avm2Code, pos: usize) -> i64 {
    code.code[pos].get_target_address()
}

#[test]
fn byte_count_shift_forward_and_backward() {
    // Forward: jump at 0 targets the last nop at 5.
    let mut code = marked(vec![
        ins(0, avm2_instructions::Jump, vec![1]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Nop, Vec::new()),
    ]);
    assert_eq!(addrs(&code), vec![0, 4, 5]);
    code.update_instruction_byte_count(0, 2, None);
    assert_eq!(addrs(&code), vec![0, 6, 7]);
    assert_eq!(code.code[0].operands, vec![3]);
    assert_eq!(jump_target(&code, 0), 7);

    // Backward: jump at 2 targets the first nop at 0.
    let mut code = marked(vec![
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Jump, vec![-6]),
    ]);
    assert_eq!(addrs(&code), vec![0, 1, 2]);
    code.update_instruction_byte_count_by_addr(1, 3, None);
    assert_eq!(addrs(&code), vec![0, 1, 5]);
    assert_eq!(code.code[2].operands, vec![-9]);
    assert_eq!(jump_target(&code, 2), 0);
}

#[test]
fn insert_and_remove_round_trip() {
    let base = marked(vec![
        ins(0, avm2_instructions::Jump, vec![1]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Nop, Vec::new()),
    ]);

    // Default mapping: jumps to pos target the new instruction.
    let mut code = base.dup();
    code.insert_instruction(2, ins(0, avm2_instructions::Nop, Vec::new()), None);
    assert_eq!(addrs(&code), vec![0, 4, 5, 6]);
    assert_eq!(code.code[0].operands, vec![1]);
    assert_eq!(jump_target(&code, 0), 5);
    code.mark_virtual_addresses();
    assert!(
        code.code
            .iter()
            .all(|ins| ins.get_virtual_address() == ins.get_address())
    );

    // Removing the inserted instruction restores the base.
    code.remove_instruction(2, None);
    assert_eq!(addrs(&code), addrs(&base));
    assert_eq!(codes(&code), codes(&base));
    assert_eq!(code.code[0].operands, base.code[0].operands);

    // mapOffsetsAfterIns: jumps to pos target after the new instruction.
    let mut code = base;
    code.insert_instruction_mapped(2, ins(0, avm2_instructions::Nop, Vec::new()), true, None);
    assert_eq!(addrs(&code), vec![0, 4, 5, 6]);
    assert_eq!(code.code[0].operands, vec![2]);
    assert_eq!(jump_target(&code, 0), 6);
}

#[test]
fn replace_instruction_shifts_and_updates_exceptions() {
    let mut code = marked(vec![
        ins(0, avm2_instructions::Jump, vec![1]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Nop, Vec::new()),
    ]);
    let mut body = empty_body();
    body.exceptions.push(ash_abc_core::structured::Exception {
        from_offset: 5,
        to_offset: 5,
        target_offset: 5,
        type_name: 0,
        variable_name: 0,
    });
    // Replace the 1-byte nop at 4 with a 2-byte getlocal.
    code.replace_instruction(
        1,
        ins(0, avm2_instructions::GetLocal, vec![0]),
        Some(&mut body),
    );
    assert_eq!(addrs(&code), vec![0, 4, 6]);
    assert_eq!(code.code[1].definition.code, avm2_instructions::GetLocal);
    assert_eq!(code.code[0].operands, vec![2]);
    assert_eq!(jump_target(&code, 0), 6);
    let exception = &body.exceptions[0];
    assert_eq!(exception.from_offset, 6);
    assert_eq!(exception.to_offset, 6);
    assert_eq!(exception.target_offset, 6);
}

#[test]
fn remove_ignored_batch_updates_offsets_and_exceptions() {
    let mut code = marked(vec![
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Jump, vec![0]),
        ins(0, avm2_instructions::Nop, Vec::new()),
    ]);
    assert_eq!(addrs(&code), vec![0, 1, 2, 6]);
    code.code[1].set_ignored(true, 0);
    let mut body = empty_body();
    body.exceptions.push(ash_abc_core::structured::Exception {
        from_offset: 0,
        to_offset: 6,
        target_offset: 6,
        type_name: 0,
        variable_name: 0,
    });
    code.remove_ignored(Some(&mut body));
    assert_eq!(
        codes(&code),
        vec![
            avm2_instructions::Nop,
            avm2_instructions::Jump,
            avm2_instructions::Nop,
        ]
    );
    assert_eq!(addrs(&code), vec![0, 1, 5]);
    assert_eq!(code.code[1].operands, vec![0]);
    assert_eq!(jump_target(&code, 1), 5);
    let exception = &body.exceptions[0];
    assert_eq!(exception.from_offset, 0);
    assert_eq!(exception.to_offset, 5);
    assert_eq!(exception.target_offset, 5);
}

#[test]
fn remove_ignored_fallback_for_gapped_addresses() {
    // Non-contiguous addresses force the per-instruction path.
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::Nop, Vec::new()));
    code.code.push(ins(10, avm2_instructions::Nop, Vec::new()));
    code.code.push(ins(20, avm2_instructions::Nop, Vec::new()));
    code.code[1].set_ignored(true, 0);
    code.remove_ignored(None);
    assert_eq!(code.code.len(), 2);
    assert_eq!(addrs(&code), vec![0, 19]);
}

#[test]
fn fix_jumps_removes_invalid_and_keeps_valid() {
    let mut code = marked(vec![
        ins(0, avm2_instructions::Jump, vec![100]),
        ins(0, avm2_instructions::IfTrue, vec![0]),
        ins(0, avm2_instructions::Nop, Vec::new()),
    ]);
    assert_eq!(addrs(&code), vec![0, 4, 8]);
    assert!(code.check_valid_offsets(None).is_err());
    code.fix_jumps("test", None);
    assert_eq!(
        codes(&code),
        vec![avm2_instructions::IfTrue, avm2_instructions::Nop,]
    );
    assert_eq!(addrs(&code), vec![0, 4]);
    assert_eq!(code.code[0].operands, vec![0]);
    assert!(code.check_valid_offsets(None).is_ok());
}

#[test]
fn inline_jump_exit_replaces_only_exit_targets() {
    let mut code = marked(vec![
        ins(0, avm2_instructions::Jump, vec![1]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
    ]);
    assert!(code.inline_jump_exit());
    assert_eq!(code.code[0].definition.code, avm2_instructions::ReturnVoid);
    assert_eq!(code.code[0].get_address(), 0);
    assert_eq!(addrs(&code), vec![0, 4, 5]);
    assert!(!code.inline_jump_exit());

    // Jump to a nop is not inlined.
    let mut code = marked(vec![
        ins(0, avm2_instructions::Jump, vec![0]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
    ]);
    assert!(!code.inline_jump_exit());
    assert_eq!(code.code[0].definition.code, avm2_instructions::Jump);
}

#[test]
fn visit_code_body_refs_and_remove_dead_code() {
    let mut code = marked(vec![
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Label, Vec::new()),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
    ]);
    let body = empty_body();
    let refs = code.compute_code_predecessors(&body);
    assert_eq!(refs[&0], vec![0]);
    assert_eq!(refs[&1], vec![0]);
    assert!(refs[&2].is_empty());
    assert!(refs[&3].is_empty());
    assert!(refs[&4].is_empty());

    let mut body = empty_body();
    let min_changed = Reference::new(-1);
    let cnt = code.remove_dead_code_ref(&mut body, &min_changed);
    assert_eq!(cnt, 3);
    assert_eq!(min_changed.get_val(), 2);
    assert_eq!(
        codes(&code),
        vec![avm2_instructions::Nop, avm2_instructions::ReturnVoid,]
    );
    assert_eq!(addrs(&code), vec![0, 1]);

    // Jump-to-self (operand 0) is removed in the second pass.
    let mut code = marked(vec![
        ins(0, avm2_instructions::Jump, vec![0]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
    ]);
    let mut body = empty_body();
    let min_changed = Reference::new(-1);
    let cnt = code.remove_dead_code_ref(&mut body, &min_changed);
    assert_eq!(cnt, 1);
    assert_eq!(min_changed.get_val(), 0);
    assert_eq!(
        codes(&code),
        vec![avm2_instructions::Nop, avm2_instructions::ReturnVoid,]
    );
    assert_eq!(addrs(&code), vec![0, 1]);
}

#[test]
fn remove_labels_and_debug_line_counts_and_shifts() {
    let mut code = marked(vec![
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::Label, Vec::new()),
        ins(0, avm2_instructions::DebugLine, vec![42]),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
    ]);
    let label_len = i64::from(code.code[1].get_bytes_length());
    let debug_len = i64::from(code.code[2].get_bytes_length());
    let return_addr = code.pos2adr(3);
    assert_eq!(code.remove_labels_and_debug_line(None), 2);
    assert_eq!(
        codes(&code),
        vec![avm2_instructions::Nop, avm2_instructions::ReturnVoid,]
    );
    assert_eq!(
        code.code[1].get_address(),
        return_addr - label_len - debug_len
    );
}

#[test]
fn reachable_helpers_walk_refs_and_branches() {
    let mut refs: HashMap<i32, Vec<i32>> = HashMap::new();
    refs.insert(0, Vec::new());
    refs.insert(1, vec![0]);
    refs.insert(2, vec![1]);
    refs.insert(3, vec![2]);

    assert!(Avm2Code::is_direct_ancestor(3, 1, &refs));
    assert!(Avm2Code::is_direct_ancestor(3, 0, &refs));
    assert!(Avm2Code::is_direct_ancestor(3, 3, &refs));
    assert!(!Avm2Code::is_direct_ancestor(1, 3, &refs));
    assert!(Avm2Code::is_direct_ancestor(-1, 99, &refs));

    let mut reachable: HashSet<i32> = HashSet::new();
    let mut visited: HashSet<i32> = HashSet::new();
    assert!(Avm2Code::get_previous_reachable_ips(
        3,
        &refs,
        &mut reachable,
        &mut visited
    ));
    assert_eq!(reachable, HashSet::from([0, 1, 2, 3]));
    assert_eq!(visited, HashSet::from([0, 1, 2, 3]));

    // Multi-reference node: both predecessor chains reach 0.
    let mut refs2: HashMap<i32, Vec<i32>> = HashMap::new();
    refs2.insert(0, Vec::new());
    refs2.insert(1, vec![0]);
    refs2.insert(2, vec![0]);
    refs2.insert(3, vec![1, 2]);
    let mut reachable: HashSet<i32> = HashSet::new();
    let mut visited: HashSet<i32> = HashSet::new();
    assert!(Avm2Code::get_previous_reachable_ips(
        3,
        &refs2,
        &mut reachable,
        &mut visited
    ));
    assert_eq!(reachable, HashSet::from([0, 1, 2, 3]));

    // Branch walk over a graph source: iftrue at 1 branches
    // to the returnvoid at 3 and falls through to nop at 2.
    let mut code = marked(vec![
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::IfTrue, vec![1]),
        ins(0, avm2_instructions::Nop, Vec::new()),
        ins(0, avm2_instructions::ReturnVoid, Vec::new()),
    ]);
    let source = Avm2GraphSource::new(
        Vec::new(),
        Rc::new(RefCell::new(fast_hash_map())),
        &Avm2GraphSourceInputs {
            code: Rc::new(RefCell::new(std::mem::take(&mut code))),
            is_static: false,
            script_index: 0,
            class_index: -1,
            local_regs: Rc::new(RefCell::new(fast_hash_map())),
            abc: Rc::new(make_abc()),
            body: None,
            local_reg_names: HashMap::new(),
        },
    );
    let mut reached: Vec<i32> = Vec::new();
    Avm2Code::get_reachable_ips(&source, 0, &mut reached);
    assert_eq!(reached, vec![0, 1, 2, 3]);
}
