// SPDX-License-Identifier: LGPL-3.0-or-later
//! AVM2Code core (offsets, bytes,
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
    let body = ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: vec![ash_abc_core::structured::Exception {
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

/// the reserved-name check must not materialize
/// one set entry per claimed local — `max_regs` is the raw
/// body header `max_locals`, so garbage bodies forced
/// ~1e9 insertions. Suffix-parse preserves the Java set
/// semantics exactly: canonical `_loc<N>_` spellings with
/// `N < max_regs` are reserved; non-canonical spellings
/// (`_loc007_`) never were in the set.
#[test]
fn local_reg_names_from_debug_huge_max_regs_suffix_parse() {
    let mut abc = make_abc();
    abc.pool.strings.push(b"_loc0_".to_vec());
    let loc0_index = i32::try_from(abc.pool.strings.len() - 1).expect("fits");
    abc.pool.strings.push(b"_loc007_".to_vec());
    let loc007_index = i32::try_from(abc.pool.strings.len() - 1).expect("fits");
    let abc_rc = Rc::new(abc);

    // Reserved canonical name at max_regs = i32::MAX:
    // excluded, and the call returns at once (pre-fix it
    // inserted 2^31-1 strings).
    let mut code = Avm2Code::new();
    code.code
        .push(ins(0, avm2_instructions::Debug, vec![1, loc0_index, 2]));
    let names = code.get_local_reg_names_from_debug(&abc_rc, i32::MAX);
    assert!(names.is_empty(), "reserved _loc0_ excluded: {names:?}");

    // Non-canonical spelling is not reserved (Java set
    // membership), so it is kept as a debug name.
    let mut code2 = Avm2Code::new();
    code2
        .code
        .push(ins(0, avm2_instructions::Debug, vec![1, loc007_index, 2]));
    let names2 = code2.get_local_reg_names_from_debug(&abc_rc, i32::MAX);
    assert_eq!(names2.get(&3).map(String::as_str), Some("_loc007_"));

    // Ordinary name with huge max_regs still resolves.
    let mut code3 = Avm2Code::new();
    code3
        .code
        .push(ins(0, avm2_instructions::Debug, vec![1, 5, 2]));
    let names3 = code3.get_local_reg_names_from_debug(&abc_rc, i32::MAX);
    assert_eq!(names3.get(&3).map(String::as_str), Some("bar"));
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
fn execute_straight_line_jump_and_not_executed() {
    use ffdec_lib::flash::EcmaValue;

    let abc_rc = Rc::new(make_abc());
    let constants = ffdec_lib::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool::new(abc_rc);

    // 40 + 2 = 42, returned.
    let mut code = Avm2Code::new();
    code.code
        .push(ins(0, avm2_instructions::PushByte, vec![40]));
    code.code.push(ins(0, avm2_instructions::PushByte, vec![2]));
    code.code.push(ins(0, avm2_instructions::Add, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::ReturnValue, Vec::new()));
    code.mark_offsets();
    assert_eq!(
        code.execute(HashMap::new(), &constants)
            .expect("execute ok"),
        Some(EcmaValue::Number(42.0))
    );

    // IfTrue jumps over PushByte+ReturnValue to the
    // ReturnVoid at the end.
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::PushByte, vec![1]));
    code.code.push(ins(0, avm2_instructions::IfTrue, vec![3]));
    code.code.push(ins(0, avm2_instructions::PushByte, vec![9]));
    code.code
        .push(ins(0, avm2_instructions::ReturnValue, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    assert_eq!(
        code.execute(HashMap::new(), &constants)
            .expect("execute ok"),
        Some(EcmaValue::Undefined),
        "taken jump skips the returnvalue"
    );

    // Not-executed path: Construct reports false in the
    // port (deferred object domain) -> Java null -> None.
    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::PushByte, vec![1]));
    code.code
        .push(ins(0, avm2_instructions::Construct, vec![0]));
    code.mark_offsets();
    assert_eq!(
        code.execute(HashMap::new(), &constants)
            .expect("execute ok"),
        None
    );

    // getRegisterCount over set/getlocal mix.
    let mut code = Avm2Code::new();
    code.code
        .push(ins(0, avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::GetLocal2, Vec::new()));
    assert_eq!(code.get_register_count(), 3);
}

#[test]
fn to_source_output_straight_line() {
    use std::cell::RefCell;

    use ffdec_lib::flash::abc::avm2::avm2_code::to_source_output::ToSourceParams;
    use ffdec_lib::graph::scope_stack::ScopeStack;
    use ffdec_lib::graph::translate_stack::TranslateStack;

    let mut code = Avm2Code::new();
    code.code.push(ins(0, avm2_instructions::PushByte, vec![5]));
    code.code
        .push(ins(0, avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(0, avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let end = code.code.len() - 1;

    let abc_rc = Rc::new(make_abc());
    let mut output = Vec::new();
    let mut max_temp = 0i32;
    let mut local_regs = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let mut local_reg_types = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let mut stack = TranslateStack::new(Some("test".to_string()));
    let mut scope_stack = ScopeStack::allowing_empty();
    let mut local_scope_stack = ScopeStack::allowing_empty();
    let mut visited = vec![false; code.code.len()];
    let mut assignment_ips = ffdec_lib::graph::fast_hasher::fast_hash_map();
    let bottom_locals = Rc::new(RefCell::new(Vec::new()));
    let mut line_start = None;
    let mut params = ToSourceParams {
        max_temp_index: &mut max_temp,
        output: &mut output,
        swf_version: 0,
        call_stack: Vec::new(),
        set_local_pos_to_get_local_pos: Rc::new(RefCell::new(
            ffdec_lib::graph::fast_hasher::fast_hash_map(),
        )),
        this_has_default_to_primitive: false,
        line_start_item: &mut line_start,
        path: "test",
        is_static: false,
        script_index: 0,
        class_index: -1,
        local_regs: &mut local_regs,
        stack: &mut stack,
        scope_stack: &mut scope_stack,
        local_scope_stack: &mut local_scope_stack,
        abc: abc_rc,
        body: None,
        start: 0,
        end,
        local_reg_names: HashMap::new(),
        local_reg_types: &mut local_reg_types,
        fully_qualified_names: Vec::new(),
        visited: Some(&mut visited),
        local_reg_assignment_ips: &mut assignment_ips,
        bottom_stack_set_locals: Rc::clone(&bottom_locals),
        used_deobfuscations: std::collections::HashSet::new(),
        seen_methods: std::collections::HashSet::new(),
        code_snapshot: Rc::new(code.clone()),
    };
    code.to_source_output(&mut params)
        .expect("toSourceOutput ok");
    assert!(params.local_regs.contains_key(&1));
    let in_output = {
        let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
        let arena = arena.borrow();
        params.output.iter().any(|id| {
            arena
                .get(*id)
                .as_any()
                .downcast_ref::<
                    ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item,
                >()
                .is_some()
        })
    };
    assert!(
        in_output
            || params
                .stack
                .output_queue
                .iter()
                .map(ffdec_lib::ir::node::Node::legacy)
                .any(|item| {
                    item.as_any()
                        .downcast_ref::<
                            ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item,
                        >()
                        .is_some()
                }),
        "setlocal item produced"
    );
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
