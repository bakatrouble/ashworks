// SPDX-License-Identifier: LGPL-3.0-or-later
//! Post-translate phases of `toGraphTargetItems`
//! (split of `to_graph_target_items` for the layout
//! limit).

use std::cell::RefCell;
use std::rc::Rc;

use crate::abc::avm2::avm2_code::to_graph_ir_finish::FinishTraitListIrInputs;
use crate::abc::avm2::avm2_code::to_graph_ir_promote_loop::{
    PromoteTraitInitializersIrInputs, PromoteTraitInitializersIrOutputs,
};
use crate::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::abc::types::traits::trait_convert::hook_install::install_shared_hooks;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::ir::final_passes;
use ffdec_graph::ir::{Dialect, ExprRef, Stmt};
use ffdec_graph::model::local_data::{CreateInputs, LocalDataParts, RenderState, SharedContext};
use ffdec_swf::dotted_chain::DottedChain;

use super::Avm2Code;
use super::to_graph_ir_finish::finish_trait_list_ir;
use super::to_graph_ir_finishing::apply_trailing_trims_ir;
use super::to_graph_ir_promote_loop::promote_trait_initializers_ir;
use super::to_graph_target_items_inputs::{ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs};
use ffdec_graph::ir::convert::BODY_CONVERSION_BUDGET;
use ffdec_graph::ir::convert::size::COMPUTED_LIMIT;
use ffdec_graph::ir::final_process::avm2::comma::lift_and_simplify_all;
use ffdec_graph::ir::final_process::avm2::final_process_all_avm2;
use ffdec_graph::ir::final_process::base_final_process_all;
use ffdec_graph::ir::final_process::cond_tails::structure_shared_conditional_tails;
use ffdec_graph::ir::stack_finish::finish_boundary;
use ffdec_graph::ir::temp_reads::collect_temp_reads_list_visible;

/// Post-translate boundary output.
pub(super) struct BoundaryOut {
    pub stmts: Vec<Stmt>,
    pub final_data: Option<FinalProcessLocalData>,
    pub local_data: LocalDataParts,
    pub conversion_dup_reads: Vec<(i32, ExprRef)>,
    pub conversion_expr_addrs: std::collections::HashMap<usize, i32>,
}

/// Boundary conversion of translated items (step-7 flip).
pub(super) fn post_translate_boundary(
    args: &ToGraphTargetItemsInputs,
    outputs: &ToGraphTargetItemsOutputs,
    constants: &Avm2ConstantPool,
    items: Vec<Stmt>,
    mut final_data: Option<FinalProcessLocalData>,
) -> BoundaryOut {
    // Step-7 flip: `translate` returns IR statements
    // directly; boundary passes run below in
    // Graph.translate order (LocalData feeds the
    // snapshot conversions and render passes).
    let mut fqn2: Vec<DottedChain> = args.fully_qualified_names.clone();
    if let Some(body_ref) = &args.body {
        for trait_ in &body_ref.traits {
            let name = constants.multiname_get_name(
                i32::try_from(trait_.name).unwrap_or(0),
                &args.used_deobfuscations,
                &[],
                false,
                true,
            );
            let chain = DottedChain::parse_with_suffix(Some(&name));
            fqn2.retain(|existing| *existing != chain);
        }
    }
    let mut local_data = LocalDataParts::create(
        args.script_index,
        &CreateInputs {
            call_stack: args.call_stack.clone(),
            abc: &args.abc,
            local_reg_names: args.local_reg_names.clone(),
            fully_qualified_names: fqn2,
            seen_methods: outputs.seen_methods.clone(),
            swf_version: args.swf_version,
            used_deobfuscations: args.used_deobfuscations.clone(),
            class_index: args.class_index,
        },
    );
    install_shared_hooks(&mut local_data.shared);
    local_data.shared.heuristic_local_names = outputs.convert_data.heuristic_local_names;
    local_data.shared.deobfuscation_mode = outputs.convert_data.deobfuscation_mode;
    let mut ctx = ffdec_graph::ir::convert::ConvertCtx::new(
        &local_data.shared,
        &local_data.state,
        Dialect::As3,
    );
    ctx.budget = Some(BODY_CONVERSION_BUDGET);
    ctx.computed_limit = Some(COMPUTED_LIMIT);
    let mut stmts = items;
    finish_boundary(&mut ctx, &mut stmts, &mut final_data);
    let mut conversion_dup_reads = std::mem::take(&mut ctx.report.dup_reads);
    let mut conversion_expr_addrs = std::mem::take(&mut ctx.report.expr_addrs);
    if let Some(data) = &mut final_data {
        conversion_dup_reads.extend(std::mem::take(&mut data.conversion_dup_reads));
        conversion_expr_addrs.extend(std::mem::take(&mut data.conversion_expr_addrs));
    }
    drop(ctx);
    BoundaryOut {
        stmts,
        final_data,
        local_data,
        conversion_dup_reads,
        conversion_expr_addrs,
    }
}

/// `finalProcessAll` phase (AVM2 override or base).
pub(super) fn run_final_process_phase(
    stmts: &mut Vec<Stmt>,
    final_data: &mut Option<FinalProcessLocalData>,
    conversion_expr_addrs: &std::collections::HashMap<usize, i32>,
    code_cell: &Rc<RefCell<Avm2Code>>,
    abc: &Rc<ash_abc_core::structured::Abc>,
) {
    // `finalProcessAll` (AVM2 override) on the IR
    // here, in legacy order; first-pass bodies
    // (`do_not_process_ifs`) skip it, as legacy did.
    if !final_data
        .as_ref()
        .is_some_and(|data| data.do_not_process_ifs)
    {
        match final_data {
            Some(data) => {
                let mut ctx = ffdec_graph::ir::final_process::avm2::Avm2FinalCtx {
                    data,
                    code: code_cell.clone(),
                    abc: abc.clone(),
                    expr_addrs: conversion_expr_addrs,
                };
                final_process_all_avm2(stmts, &mut ctx);
            }
            None => {
                base_final_process_all(stmts, Dialect::As3);
            }
        }
    }
}

/// Shared-tail structuring and final passes.
pub(super) fn structure_and_passes(
    stmts: &mut Vec<Stmt>,
) -> (
    std::collections::HashSet<i32>,
    std::collections::HashSet<i32>,
) {
    // `structureSharedConditionalTails` (Java Graph tail,
    // legacy call in Graph.translate deleted): runs on
    // the IR tree here, before the final passes, exactly
    // as in the legacy order.
    let root_snapshot = stmts.clone();
    structure_shared_conditional_tails(stmts, &root_snapshot, Dialect::As3);
    drop(root_snapshot);
    let pre_visible_reads = collect_temp_reads_list_visible(stmts);
    final_passes::drop_trailing_script_ends(stmts);
    final_passes::remove_unreachable_commands(stmts, Dialect::As3);
    final_passes::remove_unread_set_temporaries(stmts);
    let temp_declarations = final_passes::handle_set_temporary_declarations(stmts, Dialect::As3);
    lift_and_simplify_all(stmts);
    final_passes::drop_trailing_void_returns(stmts);
    (pre_visible_reads, temp_declarations)
}

/// Trait-initializer promotion and trait-list finish.
pub fn promote_and_finish_traits(
    mut stmts: Vec<Stmt>,
    args: &ToGraphTargetItemsInputs,
    outputs: &mut ToGraphTargetItemsOutputs,
    constants: &Avm2ConstantPool,
    shared: &SharedContext,
    state: &RenderState,
) -> Vec<Stmt> {
    let mut script_local_initializers: Vec<Stmt> = Vec::new();
    if let Some(init_traits_vec) = &args.init_traits {
        promote_trait_initializers_ir(
            shared,
            state,
            args.class_index,
            args.body.as_deref(),
            &args.init_trait_classes,
            &PromoteTraitInitializersIrInputs {
                constants,
                used_deobfuscations: &args.used_deobfuscations,
                initializer_type: args.initializer_type,
                method_index: args.method_index,
                is_static: args.is_static,
                abc: &args.abc,
                fully_qualified_names: &args.fully_qualified_names,
                init_traits: init_traits_vec,
            },
            &mut PromoteTraitInitializersIrOutputs {
                list: &mut stmts,
                assigned: &mut outputs.convert_data.assigned_values,
                script_local_initializers: &mut script_local_initializers,
            },
        );
    }

    apply_trailing_trims_ir(&mut stmts, args.initializer_type);

    stmts = finish_trait_list_ir(
        args.init_traits.as_deref(),
        &script_local_initializers,
        &FinishTraitListIrInputs {
            list: stmts,
            initializer_type: args.initializer_type,
            is_static: args.is_static,
            script_index: args.script_index,
            class_index: args.class_index,
            method_index: args.method_index,
            abc: &args.abc,
            assigned_snapshot: &outputs.convert_data.assigned_values,
        },
    );
    stmts
}
