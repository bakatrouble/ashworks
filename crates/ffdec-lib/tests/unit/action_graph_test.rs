// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.translateViaGraph`
//! end-to-end over reader-produced action lists
//! (straight-line, if branch, define-function
//! nesting, telltarget restructuring),
//! `ActionRegisterUsage`, and the second-pass
//! context.

use ffdec_lib::flash::action::action_graph_source::FromActionsInputs;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::action::Action;
use ffdec_lib::flash::action::action_graph::translate::{
    TranslateViaGraphParams, translate_via_graph,
};
use ffdec_lib::flash::action::action_graph_source::{ActionGraphSource, SharedActions};
use ffdec_lib::flash::action::action_list::ActionList;
use ffdec_lib::flash::action::action_register_usage::ActionRegisterUsage;
use ffdec_lib::flash::action::action_second_pass::ActionSecondPassContext;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::graph::graph_source::GraphSource;
use ffdec_lib::graph::unit_arena::alloc_source_current;
use ffdec_lib::ir::convert::convert_top_level_items;
use ffdec_lib::ir::{ExprKind, Lit, Stmt};

fn params_for(list: ActionList, version: i32) -> TranslateViaGraphParams {
    TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: false,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(list.actions)),
        version,
        static_operation: 0,
        path: "test".to_string(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    }
}

/// Translates, following the second-pass failure
/// retry (Java `actionsPartToTree` catch shape).
fn translate_full(params: &TranslateViaGraphParams) -> Vec<Stmt> {
    match translate_via_graph(params) {
        Ok((ret, _captured)) => ret,
        Err(failure) => {
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry)
                .ok()
                .map_or_else(Vec::new, |(ret, _captured)| ret)
        }
    }
}

fn has_trace_call(items: &[Stmt]) -> bool {
    items.iter().any(|item| {
        matches!(item, Stmt::Expr(expr) if matches!(&expr.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "trace")))
    })
}

#[test]
fn straight_line_trace_translates() {
    // Push "x"; Trace; End.
    let bytes: [u8; 8] = [0x96, 0x03, 0x00, 0x00, b'x', 0x00, 0x26, 0x00];
    let list = read_action_list_from_bytes(&bytes, 4);
    let params = params_for(list, 4);
    let ret = translate_full(&params);
    assert!(has_trace_call(&ret));
}

#[test]
fn if_branch_becomes_if_item() {
    // Push 1; If +6 -> Pop; Push "a"; Pop; Trace; End.
    let bytes: [u8; 22] = [
        0x96, 0x05, 0x00, 0x07, 0x01, 0x00, 0x00, 0x00, // Push int 1 (8)
        0x9D, 0x02, 0x00, 0x06, 0x00, // If +6 (5) -> 19
        0x96, 0x03, 0x00, 0x00, b'a', 0x00, // Push "a" (13)
        0x17, // Pop (19)
        0x26, // Trace (20)
        0x00,
    ];
    let list = read_action_list_from_bytes(&bytes, 4);
    let params = params_for(list, 4);
    let ret = translate_full(&params);
    assert!(ret.iter().any(|item| matches!(item, Stmt::If { .. })));
}

#[test]
fn define_function_nests_body() {
    fn as2_function_of(item: &Stmt) -> Option<ffdec_lib::ir::ExprRef> {
        match item {
            Stmt::Expr(expr) | Stmt::Push { value: Some(expr), .. } => Some(expr.clone()),
            _ => None,
        }
        .filter(|expr| matches!(&expr.kind, ExprKind::As2Function { name: Some(name), .. } if name.as_ref() == "f"))
    }

    // DefineFunction "f"() { Push "in"; Return } Push "o"; Trace; End.
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0x9B, 0x06, 0x00]);
    bytes.extend_from_slice(b"f\0");
    bytes.extend_from_slice(&[0x00, 0x00]);
    bytes.extend_from_slice(&[0x08, 0x00]);
    bytes.extend_from_slice(&[0x96, 0x04, 0x00, 0x00, b'i', b'n', 0x00]);
    bytes.push(0x3E);
    bytes.extend_from_slice(&[0x96, 0x03, 0x00, 0x00, b'o', 0x00]);
    bytes.push(0x26);
    bytes.push(0x00);
    let list = read_action_list_from_bytes(&bytes, 5);
    let params = params_for(list, 5);
    let ret = translate_full(&params);
    let funcs: Vec<ffdec_lib::ir::ExprRef> = ret.iter().filter_map(as2_function_of).collect();
    assert_eq!(funcs.len(), 1);
    assert!(matches!(&funcs[0].kind, ExprKind::As2Function { body, .. } if !body.is_empty()));
    assert!(has_trace_call(&ret));
}

#[test]
fn increment_of_register_store_hoists_undefined_define() {
    // Increment(StoreRegister(reg0 = 5)) — the register store
    // nested in the Increment operand (the row-1 `nextLevel`
    // shape). Converting Increment structurally exposes the
    // store, so define-registers-up hoists its declaration.
    // (Regression: the Increment conversion arm received the
    // item as `&dyn Any`, never matched, and the store collapsed
    // into opaque text invisible to the hoist pass.)
    use ffdec_lib::flash::action::action_graph::registers_up::make_define_registers_up;
    use ffdec_lib::flash::action::model::IncrementActionItem;
    use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
    use ffdec_lib::flash::action::model::store_register_action_item::StoreRegisterActionItem;
    use ffdec_lib::flash::action::swf4::push::{PushValue, RegisterNumber};
    use ffdec_lib::graph::item_arena::{alloc_current, current_arena, open_unit};
    use ffdec_lib::graph::model::local_data::LocalDataParts;
    use ffdec_lib::ir::Dialect;

    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
    let value = alloc_current(Box::new(DirectValueActionItem::new_value(PushValue::Int(
        5,
    ))));
    let store = alloc_current(Box::new(StoreRegisterActionItem::new(
        None,
        None,
        RegisterNumber::new(0),
        value,
        true,
    )));
    let inc = alloc_current(Box::new(IncrementActionItem::new(None, None, store)));
    let parts = LocalDataParts::new();
    let (mut body, _report) =
        convert_top_level_items(&[inc], &parts.shared, &parts.state, Dialect::As2);
    make_define_registers_up(&mut body.stmts, &mut HashSet::new());
    assert!(
        matches!(
            body.stmts.first(),
            Some(Stmt::Expr(expr))
                if matches!(&expr.kind, ExprKind::As2Store { name, define: true, value: Some(value), .. }
                    if name.as_ref() == "reg0"
                        && matches!(&value.kind, ExprKind::Lit(Lit::Undefined)))
        ),
        "first stmt should hoist the reg0 undefined define, got: {:?}",
        body.stmts
    );
}

#[test]
fn telltarget_restructures_set_target2_run() {
    // Push "/mc"; SetTarget2; (
    // Push "x"; Trace
    //); Push ""; SetTarget2; End.
    let bytes: [u8; 23] = [
        0x96, 0x05, 0x00, 0x00, b'/', b'm', b'c', 0x00, // Push "/mc"
        0x20, // SetTarget2
        0x96, 0x03, 0x00, 0x00, b'x', 0x00, // Push "x"
        0x26, // Trace
        0x96, 0x02, 0x00, 0x00, 0x00, // Push ""
        0x20, // SetTarget2
        0x00,
    ];
    let list = read_action_list_from_bytes(&bytes, 4);
    let params = params_for(list, 4);
    let ret = translate_full(&params);
    assert!(
        ret.iter()
            .any(|item| matches!(item, Stmt::As2TellTarget { .. }))
    );
}

#[test]
fn register_usage_finds_push_reads() {
    // StoreRegister 1; Push reg1; Pop; End.
    let bytes: [u8; 11] = [
        0x87, 0x01, 0x00, 0x01, // StoreRegister 1
        0x96, 0x02, 0x00, 0x04, 0x01, // Push register 1
        0x17, // Pop
        0x00,
    ];
    let list = read_action_list_from_bytes(&bytes, 5);
    let source = ActionGraphSource::from_actions(
        0,
        FromActionsInputs {
            path: "test",
            inside_do_init_action: false,
            actions: list.actions,
            version: 5,
            register_names: Rc::new(RefCell::new(HashMap::new())),
            variables: Rc::new(RefCell::new(HashMap::new())),
            functions: Rc::new(RefCell::new(HashMap::new())),
            charset: "UTF-8",
        },
    );
    let usage = ActionRegisterUsage::new(&source, 0);
    let store = source.get(0);
    let reads = usage.get_reads(store);
    assert!(reads.is_some_and(|reads| reads.len() == 1 && reads[0].pos == 0));
    // A non-store action has no recorded reads.
    let pop = source.get(2);
    assert!(usage.get_reads(pop).is_none());
}

#[test]
fn second_pass_context_labels_and_keys() {
    let context = ActionSecondPassContext::open();
    assert!(ActionSecondPassContext::current().is_some());
    let code: SharedActions = Rc::new(RefCell::new(
        read_action_list_from_bytes(&[0x26, 0x00], 4).actions,
    ));
    let key_a = ActionSecondPassContext::get_key(&code, 0, "p");
    let key_b = ActionSecondPassContext::get_key(&code, 0, "p");
    assert_eq!(key_a, key_b);
    let first = code.borrow()[0].clone_action();
    let first_rc: Rc<dyn Action> = Rc::from(first);
    let first_id = alloc_source_current(first_rc);
    let label_a = context.register_external_label(first_id);
    let label_b = context.register_external_label(first_id);
    assert_eq!(label_a, label_b);
    assert!(label_a.starts_with("addr"));
    assert_eq!(context.get_external_label(first_id), Some(label_a.clone()));
    ActionSecondPassContext::close();
    assert!(ActionSecondPassContext::current().is_none());
}
