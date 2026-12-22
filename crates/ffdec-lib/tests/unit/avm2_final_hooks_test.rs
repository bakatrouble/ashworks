// SPDX-License-Identifier: LGPL-3.0-or-later
//! `AVM2Graph` small final-process
//! hooks (`processOther`, `getPrintedChildren`,
//! `finalProcessAfter`, `getFinalData`,
//! backup/restore walked data, `prepareBranchLocalData`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::avm2_property_fixture::make_abc;
use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::Avm2Graph;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
use ffdec_lib::flash::base_local_data::BaseLocalData;
use ffdec_lib::flash::final_process_local_data::FinalProcessLocalData;
use ffdec_lib::graph::fast_hasher::fast_hash_set;
use ffdec_lib::graph::graph::GraphContext;
use ffdec_lib::graph::graph::hooks::get_final_data;
use ffdec_lib::graph::graph::hooks::process_other;
use ffdec_lib::graph::graph::hooks_dispatch::backup_walked_local_data;
use ffdec_lib::graph::graph::hooks_dispatch::prepare_branch_local_data;
use ffdec_lib::graph::graph::hooks_dispatch::restore_walked_local_data;
use ffdec_lib::graph::graph::new_graph_context_with_hooks;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::ir::final_process_avm2_cleanup::final_process_exception_sets;
use ffdec_lib::ir::temp_reads::collect_temp_reads_list;

fn local(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn avm2_graph() -> (Rc<Avm2Graph>, GraphContext) {
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    let graph = new_graph_context_with_hooks(None, None, Vec::new(), 0, hooks.clone());
    (hooks, graph)
}

fn exception_record(from_offset: u32) -> ash_abc_core::structured::Exception {
    ash_abc_core::structured::Exception {
        from_offset,
        to_offset: 0,
        target_offset: 0,
        type_name: 0,
        variable_name: 0,
    }
}

#[test]
fn process_other_strips_try_continues() {
    let (_hooks, mut graph) = avm2_graph();
    let cont = |loop_id: i64| ffdec_lib::ir::Stmt::Continue {
        label: None,
        loop_id,
    };
    let mut list: Vec<ffdec_lib::ir::Stmt> = vec![ffdec_lib::ir::Stmt::Try {
        body: vec![cont(5), cont(5)],
        catches: vec![
            ffdec_lib::ir::Catch {
                var: String::new(),
                ty: String::new(),
                body: vec![cont(5)],
            },
            ffdec_lib::ir::Catch {
                var: String::new(),
                ty: String::new(),
                body: vec![cont(9)],
            },
        ],
        finally: Some(vec![cont(5)]),
    }];
    process_other(&mut graph, &mut list, 5);
    let ffdec_lib::ir::Stmt::Try {
        body,
        catches,
        finally,
    } = &list[0]
    else {
        panic!("try stmt kept");
    };
    assert_eq!(body.len(), 1, "only the trailing continue is stripped");
    assert_eq!(catches[0].body.len(), 0, "matching catch stripped");
    assert_eq!(catches[1].body.len(), 1, "foreign-loop catch continue kept");
    assert_eq!(
        finally.as_ref().map_or(usize::MAX, Vec::len),
        0,
        "matching finally stripped"
    );
}

#[test]
fn printed_children_compound_assignment() {
    //  step 5c: the `getPrintedChildren` hook
    // was deleted with `mergeDuplicatedConditionals`;
    // its compound-assignment traversal rule (object +
    // compound value only) lives in the IR temp-read
    // walk (`ir::temp_reads`).
    use ffdec_lib::ir::{Expr, ExprKind, Stmt};
    fn temp_read(index: i32) -> ffdec_lib::ir::ExprRef {
        Expr::new(ExprKind::Temp {
            index,
            value: None,
            dup_src: false,
            dup: false,
            set: false,
            declaration: false,
        })
    }
    let assign = |compound: Option<ffdec_lib::ir::ExprRef>| {
        vec![Stmt::AssignLocal {
            reg: 3,
            value: Some(temp_read(7)),
            compound_op: compound.as_ref().map(|_| "+=".into()),
            compound_value: compound,
            ty: None,
            hide_value: false,
            declared: false,
        }]
    };
    let plain = collect_temp_reads_list(&assign(None));
    assert_eq!(plain, std::collections::HashSet::from([7]));
    let with_compound = collect_temp_reads_list(&assign(Some(temp_read(2))));
    assert_eq!(
        with_compound,
        std::collections::HashSet::from([2]),
        "compound assignment walks compound value only"
    );
}

#[test]
fn final_process_after_removes_exception_set_slot() {
    //  D3: the segment runs on IR
    // (`ir::final_process_avm2_cleanup::final_process_exception_sets`).
    use ffdec_lib::ir::{Expr, ExprKind as Ik, Stmt as IrStmt};
    let exception = Expr::new(Ik::Exception {
        variable_name: 0,
        type_name: 0,
        catch_all: false,
        display: "".into(),
    });
    let set_slot = IrStmt::Assign {
        target: Expr::new(Ik::Slot {
            display: "".into(),
            slot_index: 1,
            slot_name_index: 0,
            scope: None,
            slot_object: Some(Expr::new(Ik::Local {
                reg: 0,
                computed: None,
                ty: None,
                declared_ty: None,
            })),
            ty: None,
            declared_ty: None,
        }),
        value: Some(exception),
        compound: None,
        ty: None,
        declared: false,
    };
    let mut list: Vec<IrStmt> = vec![
        set_slot,
        IrStmt::Expr(Expr::new(Ik::Local {
            reg: 7,
            computed: None,
            ty: None,
            declared_ty: None,
        })),
    ];
    let mut data = FinalProcessLocalData::new(Vec::new());
    let addrs = std::collections::HashMap::new();
    let mut ctx = ffdec_lib::ir::final_process_avm2::Avm2FinalCtx {
        data: &mut data,
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        expr_addrs: &addrs,
    };
    final_process_exception_sets(&mut list, &mut ctx);
    assert_eq!(list.len(), 1, "exception-valued setslot removed: {list:?}");
    assert!(matches!(
        &list[0],
        IrStmt::Expr(e) if matches!(&e.kind, Ik::Local { reg: 7, .. })
    ));
}

#[test]
fn get_final_data_carries_avm2_fields() {
    let (_hooks, graph) = avm2_graph();
    let mut local_data = Avm2LocalData::new();
    local_data.local_reg_names.insert(1, "x".to_string());
    let mut expected = fast_hash_set();
    expected.insert(4);
    local_data
        .set_local_pos_to_get_local_pos
        .borrow_mut()
        .insert(3, expected.clone());
    local_data.bottom_set_locals.borrow_mut().push(42);
    let data = get_final_data(&graph, &local_data, Vec::new(), &[]);
    assert_eq!(
        data.avm2_local_reg_names.get(&1).map(String::as_str),
        Some("x")
    );
    assert_eq!(data.register_usage.get(&3), Some(&expected));
    assert_eq!(data.avm2_bottom_set_locals, vec![42]);
}

#[test]
fn backup_restore_walked_data() {
    let (_hooks, graph) = avm2_graph();
    let mut local_data = Avm2LocalData::new();
    local_data.parsed_exceptions.push(exception_record(1));
    local_data.parsed_exception_ids.push(7);
    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data));
    let backup = {
        let borrowed = cell.borrow();
        backup_walked_local_data(&graph, &*borrowed)
    };
    assert!(backup.is_some());
    {
        let mut borrowed = cell.borrow_mut();
        let data = borrowed
            .as_any_mut()
            .downcast_mut::<Avm2LocalData>()
            .expect("avm2 local data");
        data.parsed_exceptions.push(exception_record(2));
        data.parsed_exception_ids.push(8);
    }
    restore_walked_local_data(&graph, &cell, backup);
    let borrowed = cell.borrow();
    let data = borrowed
        .as_any()
        .downcast_ref::<Avm2LocalData>()
        .expect("avm2 local data");
    assert_eq!(data.parsed_exceptions.len(), 1, "exceptions restored");
    assert_eq!(data.parsed_exception_ids, vec![7], "exception ids restored");
}

#[test]
fn prepare_branch_freshens_local_scope_stack() {
    let (_hooks, graph) = avm2_graph();
    let local_data = Avm2LocalData::new();
    local_data
        .local_scope_stack
        .borrow_mut()
        .push(alloc_current(local(4)));
    let cell: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(local_data));
    let prepared = prepare_branch_local_data(&graph, &cell);
    let borrowed = prepared.borrow();
    let data = borrowed
        .as_any()
        .downcast_ref::<Avm2LocalData>()
        .expect("avm2 local data");
    assert_eq!(
        data.local_scope_stack.borrow().items().len(),
        1,
        "scope stack contents copied"
    );
    let original = cell.borrow();
    let original_data = original
        .as_any()
        .downcast_ref::<Avm2LocalData>()
        .expect("avm2 local data");
    assert!(
        !Rc::ptr_eq(&data.local_scope_stack, &original_data.local_scope_stack),
        "local scope stack is a fresh cell"
    );
    assert!(
        Rc::ptr_eq(&data.scope_stack, &original_data.scope_stack),
        "the shared scope stack stays aliased like Java"
    );
}
