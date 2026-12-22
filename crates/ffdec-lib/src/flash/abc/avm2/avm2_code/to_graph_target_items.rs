// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2Code.toGraphTargetItems`: graph
//! translation entry plus trait-initializer promotion.
//! Cutover: the legacy graph list converts to IR right
//! after `translateViaGraph` (see `to_graph_ir_*`).

use crate::flash::abc::avm2::avm2_code::to_graph_ir_finish::FinishTraitListIrArgs;
use crate::flash::abc::avm2::avm2_code::to_graph_ir_promote_loop::PromoteTraitInitializersIrArgs;
use crate::flash::abc::avm2::graph::avm2_graph::TranslateViaGraphArgs;
use crate::graph::model::local_data::CreateArgs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::avm2_code::inject_declare_ir::{DeclaredReg, DeclaredRegisters};
use crate::flash::abc::avm2::avm2_code::inject_ir::{InjectState, inject_declarations_ir};
use crate::flash::abc::avm2::avm2_code::inject_ir_begin::unite_locals_declaration_types_ir;
use crate::flash::abc::avm2::graph::avm2_graph::translate_via_graph;
use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type::multiname_to_type;
use crate::flash::abc::avm2::model::avm2_item::local_reg_name;
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_CLASS_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::LocalData;
use crate::graph::type_item::TypeItem;
use crate::ir::convert::convert_ty_opt;
use crate::ir::final_passes;
use crate::ir::{Body, Dialect};

use super::Avm2Code;

type LocalRegsMap = FastHashMap<i32, ItemId>;
use super::to_graph_ir_finish::finish_trait_list_ir;
use super::to_graph_ir_promote_loop::promote_trait_initializers_ir;
use super::to_graph_ir_tail::apply_trailing_trims_ir;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::graph::fast_hasher::{FastHashMap, fast_hash_map};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::ir::cond_tails::structure_shared_conditional_tails;
use crate::ir::convert::BODY_CONVERSION_BUDGET;
use crate::ir::convert::size::COMPUTED_LIMIT;
use crate::ir::final_process::base_final_process_all;
use crate::ir::final_process_avm2::final_process_all_avm2;
use crate::ir::final_process_avm2_comma::lift_and_simplify_all;
use crate::ir::resolve_pops::promote_unpopped_pushes;
use crate::ir::resolve_pops::resolve_pops_after_exit_ifs;
use crate::ir::resolve_pops_tree::resolve_pops_tree;
use crate::ir::stack_finish::finish_boundary;
use crate::ir::temp_reads::collect_temp_reads_list_visible;

use super::to_graph_target_items_args::{InjectIrDeclarationsArgs, ToGraphTargetItemsArgs};

impl Avm2Code {
    /// Java `toGraphTargetItems`, returning the
    /// structured IR body (the cutover happens inside this fn).
    #[expect(
        clippy::too_many_lines,
        reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
    )]
    #[must_use]
    pub fn to_graph_target_items(&mut self, args: ToGraphTargetItemsArgs<'_, '_, '_>) -> Body {
        let ToGraphTargetItemsArgs {
            used_deobfuscations,
            swf_version,
            call_stack,
            abc_index,
            this_has_default_to_primitive,
            convert_data,
            path,
            method_index,
            is_static,
            script_index,
            class_index,
            abc,
            body,
            local_reg_names,
            scope_stack,
            initializer_type,
            fully_qualified_names,
            init_traits,
            static_operation,
            local_reg_assignment_ips,
            init_trait_classes,
            seen_methods,
        } = args;
        self.init_to_source();
        let constants = Avm2ConstantPool::new(abc.clone());
        let reg_count = self.get_register_count();
        let mut local_regs: LocalRegsMap = fast_hash_map();
        // Upstream bug preserved: the Java loop always puts
        // key 0, so one fresh undefined item at key 0 when
        // reg_count > 0 (collapsed to a single insert; the
        // literal loop hangs on garbage register counts).
        if reg_count > 0 {
            let undefined = alloc_current(Box::new(UndefinedAvm2Item::new(None, None)));
            local_regs.insert(0, undefined);
        }
        let mut local_reg_types: FastHashMap<i32, ItemId> = fast_hash_map();
        if let Some(method) = abc
            .methods
            .get(usize::try_from(method_index).unwrap_or(usize::MAX))
        {
            for (i, param_type) in method.params.iter().enumerate() {
                if let Some(type_item) = multiname_to_type(
                    &constants,
                    &used_deobfuscations,
                    i32::try_from(*param_type).unwrap_or(0),
                ) {
                    let key = i32::try_from(i).unwrap_or(0) + 1;
                    local_reg_types.insert(key, type_item);
                }
            }
        }
        let code_cell = Rc::new(RefCell::new(self.dup()));
        // Java passes the same localRegs/localRegTypes
        // maps to both attempts; share the cells here.
        let local_regs_cell = Rc::new(RefCell::new(local_regs));
        let local_reg_types_cell = Rc::new(RefCell::new(local_reg_types));
        let translate = |second_pass| {
            translate_via_graph(TranslateViaGraphArgs {
                used_deobfuscations: used_deobfuscations.clone(),
                swf_version,
                second_pass_data: second_pass,
                call_stack: call_stack.clone(),
                abc_index: abc_index.clone(),
                path,
                code: code_cell.clone(),
                abc: abc.clone(),
                body: body.clone(),
                is_static,
                script_index,
                class_index,
                local_regs: local_regs_cell.clone(),
                scope_stack: scope_stack.clone(),
                local_reg_names: local_reg_names.clone(),
                local_reg_types: local_reg_types_cell.clone(),
                fully_qualified_names: fully_qualified_names.clone(),
                static_operation,
                local_reg_assignment_ips: local_reg_assignment_ips.clone(),
                this_has_default_to_primitive,
                seen_methods: seen_methods.clone(),
            })
        };
        let (items, mut final_data) = match translate(None) {
            Ok(pair) => pair,
            Err(second_pass) => translate(Some(second_pass.get_data().clone())).unwrap_or_default(),
        };

        // Step-7 flip: `translate` returns IR statements
        // directly; boundary passes run below in
        // Graph.translate order (LocalData feeds the
        // snapshot conversions and render passes).
        let mut fqn2: Vec<DottedChain> = fully_qualified_names.clone();
        if let Some(body_ref) = &body {
            for trait_ in &body_ref.traits {
                let name = constants.multiname_get_name(
                    i32::try_from(trait_.name).unwrap_or(0),
                    &used_deobfuscations,
                    &[],
                    false,
                    true,
                );
                let chain = DottedChain::parse_with_suffix(Some(&name));
                fqn2.retain(|existing| *existing != chain);
            }
        }
        let mut local_data = LocalData::create(CreateArgs {
            call_stack: call_stack.clone(),
            abc: &abc,
            local_reg_names: local_reg_names.clone(),
            fully_qualified_names: fqn2,
            seen_methods: seen_methods.clone(),
            swf_version,
            used_deobfuscations: used_deobfuscations.clone(),
            class_index,
            script_index,
        });
        local_data.heuristic_local_names = convert_data.heuristic_local_names;
        local_data.deobfuscation_mode = convert_data.deobfuscation_mode;
        let mut ctx = crate::ir::convert::ConvertCtx::new(&local_data, Dialect::As3);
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
        resolve_pops_after_exit_ifs(&mut stmts);
        resolve_pops_tree(&mut stmts);
        promote_unpopped_pushes(&mut stmts, false);
        // `finalProcessAll` (AVM2 override) on the IR
        // here, in legacy order; first-pass bodies
        // (`do_not_process_ifs`) skip it, as legacy did.
        if !final_data
            .as_ref()
            .is_some_and(|data| data.do_not_process_ifs)
        {
            match &mut final_data {
                Some(data) => {
                    let mut ctx = crate::ir::final_process_avm2::Avm2FinalCtx {
                        data,
                        code: code_cell.clone(),
                        abc: abc.clone(),
                        expr_addrs: &conversion_expr_addrs,
                    };
                    final_process_all_avm2(&mut stmts, &mut ctx);
                }
                None => {
                    base_final_process_all(&mut stmts, Dialect::As3);
                }
            }
        }
        drop(final_data);
        // `structureSharedConditionalTails` (Java Graph tail,
        // legacy call in Graph.translate deleted): runs on
        // the IR tree here, before the final passes, exactly
        // as in the legacy order.
        let root_snapshot = stmts.clone();
        structure_shared_conditional_tails(&mut stmts, &root_snapshot, Dialect::As3);
        drop(root_snapshot);
        let pre_visible_reads = collect_temp_reads_list_visible(&stmts);
        final_passes::drop_trailing_script_ends(&mut stmts);
        final_passes::remove_unreachable_commands(&mut stmts, Dialect::As3);
        final_passes::remove_unread_set_temporaries(&mut stmts);
        let temp_declarations =
            final_passes::handle_set_temporary_declarations(&mut stmts, Dialect::As3);
        lift_and_simplify_all(&mut stmts);
        final_passes::drop_trailing_void_returns(&mut stmts);
        let mut script_local_initializers: Vec<crate::ir::Stmt> = Vec::new();
        if let Some(init_traits_vec) = &init_traits {
            promote_trait_initializers_ir(PromoteTraitInitializersIrArgs {
                list: &mut stmts,
                constants: &constants,
                used_deobfuscations: &used_deobfuscations,
                initializer_type,
                method_index,
                is_static,
                class_index,
                abc: &abc,
                body: body.as_deref(),
                fully_qualified_names: &fully_qualified_names,
                init_traits: init_traits_vec,
                init_trait_classes: &init_trait_classes,
                assigned: &mut convert_data.assigned_values,
                script_local_initializers: &mut script_local_initializers,
                ld: &local_data,
            });
        }

        apply_trailing_trims_ir(&mut stmts, initializer_type);

        stmts = finish_trait_list_ir(FinishTraitListIrArgs {
            list: stmts,
            initializer_type,
            is_static,
            script_index,
            class_index,
            method_index,
            abc: &abc,
            assigned_snapshot: &convert_data.assigned_values,
            init_traits: init_traits.as_deref(),
            script_local_initializers: &script_local_initializers,
        });
        if stmts.is_empty()
            && (initializer_type == TRAIT_CLASS_INITIALIZER
                || initializer_type == TRAIT_SCRIPT_INITIALIZER)
        {
            return Body {
                stmts,
                dialect: Dialect::As3,
                temp_declarations,
            };
        }

        if let Some(body_ref) = &body {
            inject_ir_declarations(InjectIrDeclarationsArgs {
                stmts: &mut stmts,
                abc: &abc,
                body: body_ref,
                method_index,
                constants: &constants,
                used_deobfuscations: &used_deobfuscations,
                local_reg_names: &local_reg_names,
                reg_count,
            });
        }
        // Script/class promotion may have moved a temp's
        // only readers into trait-slot-const values,
        // orphaning its top-level declaration; sweep those
        // orphans (regular method bodies are never
        // recounted, matching the legacy order).
        if initializer_type == TRAIT_CLASS_INITIALIZER
            || initializer_type == TRAIT_SCRIPT_INITIALIZER
        {
            final_passes::remove_promoted_orphan_temporaries(
                &mut stmts,
                &conversion_dup_reads,
                &pre_visible_reads,
            );
        }
        Body {
            stmts,
            dialect: Dialect::As3,
            temp_declarations,
        }
    }
}

/// Parameter-seeded declaration injection + type
/// unification (Java declarations tail of
/// `toGraphTargetItems`; legacy port in
/// `to_graph_items_declarations.rs`, IR ports in
/// `inject_ir*`).
fn inject_ir_declarations(args: InjectIrDeclarationsArgs<'_, '_, '_, '_, '_, '_>) {
    let InjectIrDeclarationsArgs {
        stmts,
        abc,
        body,
        method_index,
        constants,
        used_deobfuscations,
        local_reg_names,
        reg_count,
    } = args;
    // Sparse registry: Java's map allocates
    // nothing per index; reg_limit only gates seeded
    // parameter slots, never an allocation size.
    let mut declared: DeclaredRegisters = fast_hash_map();
    let reg_limit = usize::try_from(reg_count).unwrap_or(0);
    let param_types = &abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
        .map_or_else(Vec::new, |method| method.params.clone());
    let flags = abc
        .methods
        .get(usize::try_from(method_index).unwrap_or(usize::MAX))
        .map_or(0, |method| method.flags);
    let param_ty = |param_type: u32| -> Option<crate::ir::TypeExpr> {
        if param_type == 0 {
            None
        } else {
            let chain = constants.multiname_get_name_with_namespace(
                i32::try_from(param_type).unwrap_or(0),
                used_deobfuscations,
                true,
            );
            convert_ty_opt(Some(alloc_current(Box::new(TypeItem::from_chain(chain)))))
        }
    };
    // Seed parameter/arguments/rest slots (bounded by
    // reg_limit, previous dense behavior); flags:
    // 1=need_arguments, 4=need_rest (MethodInfo).
    let seed = |reg: i32, ty: Option<crate::ir::TypeExpr>, declared: &mut DeclaredRegisters| {
        if usize::try_from(reg).unwrap_or(usize::MAX) < reg_limit {
            declared.insert(
                reg,
                DeclaredReg {
                    ty,
                    is_null: false,
                    is_undefined: false,
                    is_numeric_default: false,
                },
            );
        }
    };
    let mut r: i32 = 1;
    for param_type in param_types {
        seed(r, param_ty(*param_type), &mut declared);
        r += 1;
    }
    for flag in [1u8, 4u8] {
        if flags & flag == flag {
            seed(
                r,
                convert_ty_opt(Some(alloc_current(Box::new(TypeItem::array())))),
                &mut declared,
            );
            r += 1;
        }
    }
    let param_names: Vec<String> = (0..r)
        .map(|ir| local_reg_name(local_reg_names, ir, used_deobfuscations))
        .collect();
    let mut state = InjectState::new(used_deobfuscations, constants, declared);
    inject_declarations_ir(&mut state, 0, &param_names, stmts, 1, body);
    let declared_registers = std::mem::take(&mut state.declared_registers);
    unite_locals_declaration_types_ir(stmts, &declared_registers);
}
