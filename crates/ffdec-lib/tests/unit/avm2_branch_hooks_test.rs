// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Graph` branch-command,
//! if-expression and ternar hooks.

use ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2ItemInputs;
use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::Avm2Graph;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::graph::GraphContext;
use ffdec_lib::graph::graph::print_state::{PrintCx, PrintInputs, PrintOutput};
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::throw_state::ThrowState;
use ffdec_lib::graph::translate_stack::TranslateStack;
use ffdec_lib::helpers::reference::Reference;
use ffdec_lib::ir::print_arena::empty_stmt_list;
use ffdec_lib::ir::{BinOp, Expr, ExprKind, ExprRef, Lit, Stmt};

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::graph::graph::hooks::get_if_expression;
use ffdec_lib::graph::graph::hooks::handle_ternar;
use ffdec_lib::graph::graph::hooks::make_all_branch_commands_cmd;
use ffdec_lib::graph::graph::hooks::make_all_commands;
use ffdec_lib::graph::graph::new_graph_context_with_hooks;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::current_arena;

fn local(reg: i32) -> GraphItem {
    GraphItem::from(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn local_expr(reg: i32) -> ExprRef {
    Expr::new(ExprKind::Local {
        reg,
        computed: None,
        ty: None,
        declared_ty: None,
    })
}

fn graph_with_version(swf_version: i32) -> GraphContext {
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version,
        abc_index: None,
    });
    new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks)
}

fn new_function_item() -> GraphItem {
    GraphItem::from(NewFunctionAvm2Item::new(
        0,
        None,
        &NewFunctionAvm2ItemInputs {
            instruction: None,
            line_start_ins: None,
            function_name: String::new(),
            path: String::new(),
            is_static: false,
            script_index: 0,
            class_index: 0,
            abc: Rc::new(make_abc()),
        },
    ))
}

#[test]
fn make_all_commands_strips_new_function() {
    let graph = graph_with_version(10);
    let mut stack = TranslateStack::new(None);
    stack.set_connected_output(0, Vec::new(), None);
    stack.push(alloc_current(new_function_item()));
    stack.push(alloc_current(local(1)));
    let mut commands: Vec<ItemId> = Vec::new();
    make_all_commands(&graph, &mut commands, &mut stack);
    let arena = current_arena().expect("unit arena");
    let arena = arena.borrow();
    assert!(
        commands
            .iter()
            .all(|id| arena.get(*id).as_item::<NewFunctionAvm2Item>().is_none()),
        "newfunction stack item stripped before the base move"
    );
    assert!(!commands.is_empty(), "remaining stack items moved");
}

#[test]
fn make_all_branch_commands_keeps_new_function_for_ternar() {
    let graph = graph_with_version(10);
    let mut stack = TranslateStack::new(None);
    stack.set_connected_output(0, Vec::new(), None);
    stack.push(alloc_current(new_function_item()));
    let list = empty_stmt_list();
    let has_empty = Reference::new(false);
    let mut found_gotos: Vec<Option<String>> = Vec::new();
    let mut part_codes = Vec::new();
    let mut part_code_pos = Vec::new();
    let mut visited = Vec::new();
    let mut loops = Vec::new();
    let mut throw_states: Vec<ThrowState> = Vec::new();
    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(BaseLocalDataBase::new()));
    let mut cx = PrintCx {
        output: PrintOutput {
            found_gotos: &mut found_gotos,
            part_codes: &mut part_codes,
            part_code_pos: &mut part_code_pos,
            visited: &mut visited,
            loops: &mut loops,
        },
        inputs: PrintInputs {
            has_empty_stack_pops: &has_empty,
            local_data: &cell,
            all_parts: &[],
            throw_states: &mut throw_states,
            static_operation: 0,
            path: None,
        },
    };
    make_all_branch_commands_cmd(&graph, &mut cx, &list, &mut stack, true);
    let has_new_function = list.borrow().items().iter().any(|item| {
        matches!(item, Stmt::Push { value: Some(value), .. } | Stmt::Expr(value) if matches!(value.kind, ExprKind::FunctionRef { .. }))
    });
    assert!(has_new_function, "ternar candidates keep new-functions");
}

#[test]
fn get_if_expression_dup_setlocal() {
    let graph = graph_with_version(10);
    let mut stack = TranslateStack::new(None);
    stack.push(alloc_current(local(0)));
    let mut set_local = SetLocalAvm2Item::new(None, None, 2, Some(alloc_current(local(5))), None);
    set_local.directly_caused_by_dup = true;
    stack.set_mark("firstSetLocal", alloc_current(Box::new(set_local)));
    let mut output: Vec<Stmt> = Vec::new();
    let result = get_if_expression(&graph, &BaseLocalDataBase::new(), &mut stack, &mut output);
    let result_reg = result.map(|expr| match &expr.kind {
        ExprKind::Local { reg, .. } => *reg,
        _ => -1,
    });
    assert_eq!(result_reg, Some(0), "popped result is the stack top");
    assert_eq!(output.len(), 1, "dup setlocal clone appended to output");
    let hidden = stack
        .mark_rc("firstSetLocal")
        .as_ref()
        .and_then(|mark| mark.as_item::<SetLocalAvm2Item>())
        .is_some_and(|set_local| set_local.hide_value);
    assert!(hidden, "marked setlocal value hidden");
}

fn member_expr(object_reg: i32) -> ExprRef {
    Expr::new(ExprKind::Member {
        base: Some(local_expr(object_reg)),
        display: Rc::from("prop"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    })
}

fn null_expr() -> ExprRef {
    Expr::new(ExprKind::Lit(Lit::Null))
}

#[test]
fn handle_ternar_eq_null_folds_property() {
    let cond = Expr::new(ExprKind::Binary {
        op: BinOp::Eq,
        left: local_expr(0),
        right: null_expr(),
        coerce_left: None,
        coerce_right: None,
    });
    let old = handle_ternar(
        &graph_with_version(10),
        cond.clone(),
        local_expr(1),
        member_expr(0),
    );
    assert!(
        matches!(old.kind, ExprKind::Conditional { .. }),
        "swf < 50 keeps the ternar"
    );
    let folded = handle_ternar(&graph_with_version(50), cond, local_expr(1), member_expr(0));
    assert!(
        matches!(
            &folded.kind,
            ExprKind::Member {
                null_cond: true,
                ..
            }
        ),
        "eq-null folds to the null-conditioned property access"
    );
}

#[test]
fn handle_ternar_neq_null_folds_null_coalesce() {
    let graph = graph_with_version(50);
    let cond = Expr::new(ExprKind::Binary {
        op: BinOp::Neq,
        left: local_expr(0),
        right: null_expr(),
        coerce_left: None,
        coerce_right: None,
    });
    let folded = handle_ternar(&graph, cond, local_expr(0), local_expr(1));
    assert!(
        matches!(
            &folded.kind,
            ExprKind::Binary {
                op: BinOp::NullCoalesce,
                ..
            }
        ),
        "neq-null folds to null-coalesce"
    );
}
