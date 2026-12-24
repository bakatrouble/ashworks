// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Code.toGraphTargetItems`
//! straight line + slot-collection helpers.

use ffdec_avm2::abc::avm2::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_avm2::abc::avm2::avm2_code::Avm2Code;
use ffdec_avm2::abc::avm2::avm2_code::Avm2CodeToGraphExt;
use ffdec_avm2::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
use ffdec_avm2::abc::avm2::instructions::avm2_instructions;
use ffdec_avm2::abc::types::convert_data::ConvertData;
use ffdec_graph::scope_stack::ScopeStack;

use crate::avm2_property_fixture::make_abc;
use ffdec_graph::fast_hasher::fast_hash_map;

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
        &ToGraphTargetItemsInputs {
            used_deobfuscations: HashSet::new(),
            swf_version: 10,
            call_stack: Vec::new(),
            abc_index: None,
            this_has_default_to_primitive: false,
            path: "test",
            method_index: 0,
            is_static: false,
            script_index: 0,
            class_index: -1,
            abc: Rc::new(make_abc()),
            body: Some(body()),
            local_reg_names: HashMap::new(),
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            initializer_type: 0,
            fully_qualified_names: Vec::new(),
            init_traits: None,
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            init_trait_classes: Vec::new(),
        },
        &mut ToGraphTargetItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut seen_methods,
        },
    );
    assert!(!body_ir.stmts.is_empty(), "graph items produced");
    assert!(
        body_ir.stmts.iter().any(|stmt| {
            matches!(
                stmt,
                ffdec_graph::ir::Stmt::AssignLocal { declared: true, .. }
            ) || matches!(
                stmt,
                ffdec_graph::ir::Stmt::Expr(e)
                    if matches!(e.kind, ffdec_graph::ir::ExprKind::AssignLocal { .. })
            )
        }),
        "declaration or setlocal produced"
    );
}

/// A register reused with a conflicting type after its first
/// declaration widens the printed declaration to `*` (Java's shared
/// `DeclarationAVM2Item` mutates to `UNBOUNDED`,
/// `AVM2Code.java:2363-2365`): `var _loc1_: String = …` followed by
/// a `Number` assignment must not keep the `String` declaration,
/// which recompiles into a coercion of the number to `String`.
#[test]
fn register_reuse_with_conflicting_type_widens_declaration() {
    let mut code = Avm2Code::new();
    code.code.push(ins(avm2_instructions::PushString, vec![4]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code.push(ins(avm2_instructions::PushDouble, vec![0]));
    code.code
        .push(ins(avm2_instructions::SetLocal1, Vec::new()));
    code.code
        .push(ins(avm2_instructions::GetLocal1, Vec::new()));
    code.code.push(ins(avm2_instructions::Pop, Vec::new()));
    code.code
        .push(ins(avm2_instructions::ReturnVoid, Vec::new()));
    code.mark_offsets();
    let mut convert_data = ConvertData::new();
    let mut seen_methods: HashSet<i32> = HashSet::new();
    let body_ir = code.to_graph_target_items(
        &ToGraphTargetItemsInputs {
            used_deobfuscations: HashSet::new(),
            swf_version: 10,
            call_stack: Vec::new(),
            abc_index: None,
            this_has_default_to_primitive: false,
            path: "test",
            method_index: 0,
            is_static: false,
            script_index: 0,
            class_index: -1,
            abc: Rc::new(make_abc()),
            body: Some(body()),
            local_reg_names: HashMap::new(),
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            initializer_type: 0,
            fully_qualified_names: Vec::new(),
            init_traits: None,
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            init_trait_classes: Vec::new(),
        },
        &mut ToGraphTargetItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut seen_methods,
        },
    );
    let declared_ty = body_ir.stmts.iter().find_map(|stmt| match stmt {
        ffdec_graph::ir::Stmt::AssignLocal {
            reg: 1,
            ty,
            declared: true,
            ..
        } => Some(ty.as_ref().map(|t| t.as_str().to_string())),
        ffdec_graph::ir::Stmt::Expr(e) => match &e.kind {
            ffdec_graph::ir::ExprKind::AssignLocal {
                reg: 1,
                declared_ty,
                ..
            } if declared_ty.is_some() => {
                Some(declared_ty.as_ref().map(|t| t.as_str().to_string()))
            }
            _ => None,
        },
        _ => None,
    });
    assert_eq!(
        declared_ty,
        Some(Some("*".to_string())),
        "conflicting register reuse must widen the declaration: {:?}",
        body_ir.stmts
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
        &ToGraphTargetItemsInputs {
            used_deobfuscations: HashSet::new(),
            swf_version: 10,
            call_stack: Vec::new(),
            abc_index: None,
            this_has_default_to_primitive: false,
            path: "test",
            method_index: 0,
            is_static: false,
            script_index: 0,
            class_index: 0,
            abc: Rc::new(make_abc()),
            body: Some(body()),
            local_reg_names: HashMap::new(),
            scope_stack: Rc::new(RefCell::new(ScopeStack::new(true))),
            initializer_type: -1,
            fully_qualified_names: Vec::new(),
            init_traits: Some(traits),
            static_operation: 0,
            local_reg_assignment_ips: Rc::new(RefCell::new(fast_hash_map())),
            init_trait_classes: Vec::new(),
        },
        &mut ToGraphTargetItemsOutputs {
            convert_data: &mut convert_data,
            seen_methods: &mut seen_methods2,
        },
    );
    assert!(!body_ir.stmts.is_empty(), "items produced with init traits");
    assert!(
        convert_data.assigned_values.is_empty(),
        "no promotion without a matching property init"
    );
}
