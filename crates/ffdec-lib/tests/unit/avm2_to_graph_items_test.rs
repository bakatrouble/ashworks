// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Code.toGraphTargetItems`
//! straight line + slot-collection helpers.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_lib::flash::abc::avm2::instructions::avm2_instructions;
use ffdec_lib::flash::abc::types::convert_data::ConvertData;
use ffdec_lib::graph::scope_stack::ScopeStack;

use crate::avm2_property_fixture::make_abc;

fn ins(code: i32, operands: Vec<i32>) -> Avm2Instruction {
    Avm2Instruction::new_with_code(0, code, operands)
}

fn straight_code() -> Avm2Code {
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushByte, vec![5]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    code
}

fn body() -> Rc<ash_abc_core::structured::MethodBody> {
    Rc::new(ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 1,
        max_locals: 2,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: Vec::new(),
    })
}

#[test]
fn to_graph_target_items_straight_line() {
    let mut code = straight_code();
    let mut convert_data = ConvertData::new();
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let body_ir = code.to_graph_target_items(
        HashSet::new(),
        10,
        Vec::new(),
        None,
        false,
        &mut convert_data,
        "test",
        0,
        false,
        0,
        -1,
        Rc::new(make_abc()),
        Some(body()),
        HashMap::new(),
        Rc::new(RefCell::new(ScopeStack::new(true))),
        0,
        Vec::new(),
        None,
        0,
        Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
        Vec::new(),
        &mut seen_methods,
    );
    assert!(!body_ir.stmts.is_empty(), "graph items produced");
    assert!(
        body_ir.stmts.iter().any(|stmt| {
            matches!(
                stmt,
                ffdec_lib::ir::Stmt::AssignLocal { declared: true, .. }
            ) || matches!(
                stmt,
                ffdec_lib::ir::Stmt::Expr(e)
                    if matches!(e.kind, ffdec_lib::ir::ExprKind::AssignLocal { .. })
            )
        }),
        "declaration or setlocal produced"
    );
}

#[test]
fn to_graph_target_items_with_init_traits_no_match() {
    let mut code = straight_code();
    let mut convert_data = ConvertData::new();
    // Slot trait (tag 0) named by multiname 1 with no
    // ABC constant value: promotion loop breaks on the
    // first non-property item (instance initializer).
    let traits = vec![ash_abc_core::structured::Trait {
        name: 1,
        kind: 0,
        slot_or_disp: 1,
        type_or_target: 0,
        value: 0,
        value_kind: 0,
        metadata: None,
    }];
    let mut seen_methods2: HashSet<i32> = HashSet::new();
    let body_ir = code.to_graph_target_items(
        HashSet::new(),
        10,
        Vec::new(),
        None,
        false,
        &mut convert_data,
        "test",
        0,
        false,
        0,
        0,
        Rc::new(make_abc()),
        Some(body()),
        HashMap::new(),
        Rc::new(RefCell::new(ScopeStack::new(true))),
        -1,
        Vec::new(),
        Some(traits),
        0,
        Rc::new(RefCell::new(ffdec_lib::graph::fast_hasher::fast_hash_map())),
        Vec::new(),
        &mut seen_methods2,
    );
    assert!(!body_ir.stmts.is_empty(), "items produced with init traits");
    assert!(
        convert_data.assigned_values.is_empty(),
        "no promotion without a matching property init"
    );
}
