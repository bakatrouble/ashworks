// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AVM2Code.toGraphTargetItems`: graph
//! translation entry plus trait-initializer promotion.
//! Cutover: the legacy graph list converts to IR right
//! after `translateViaGraph` (see `to_graph_ir_*`).

use crate::abc::avm2::graph::TranslateViaGraphInputs;
use std::cell::RefCell;
use std::rc::Rc;

/// Dialect-side graph-target translation on
/// [`Avm2Code`] (Java `toGraphTargetItems`).
pub trait Avm2CodeToGraphExt {
    /// Runs graph translation with the second-pass retry.
    fn translate_items(
        args: &ToGraphTargetItemsInputs,
        outputs: &ToGraphTargetItemsOutputs,
        code_cell: &Rc<RefCell<Avm2Code>>,
        local_regs_cell: &Rc<RefCell<FastHashMap<i32, ItemId>>>,
        local_reg_types_cell: &Rc<RefCell<FastHashMap<i32, ItemId>>>,
    ) -> (Vec<Stmt>, Option<FinalProcessLocalData>);

    /// Java `toGraphTargetItems`, returning the
    /// structured IR body (the cutover happens inside
    /// this fn).
    fn to_graph_target_items(
        &mut self,
        inputs: &ToGraphTargetItemsInputs,
        outputs: &mut ToGraphTargetItemsOutputs,
    ) -> Body;
}
use crate::abc::avm2::avm2_code::inject_declare_ir::{DeclaredReg, DeclaredRegisters};
use crate::abc::avm2::avm2_code::inject_ir::{InjectState, inject_declarations_ir};
use crate::abc::avm2::avm2_code::inject_ir_begin::unite_locals_declaration_types_ir;
use crate::abc::avm2::graph::translate_via_graph;
use crate::abc::avm2::model::avm2_item::local_reg_name;
use crate::abc::types::traits::trait_convert::{TRAIT_CLASS_INITIALIZER, TRAIT_SCRIPT_INITIALIZER};
use ffdec_graph::fast_hasher::FastHashMap;
use ffdec_graph::final_process_local_data::FinalProcessLocalData;
use ffdec_graph::ir::convert::convert_ty_opt;
use ffdec_graph::ir::final_passes;
use ffdec_graph::ir::{Body, Dialect, Stmt};
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::type_item::TypeItem;

use super::Avm2Code;
use super::dup::Avm2CodeDupExt;
use super::execute::Avm2CodeExecuteExt;

use ffdec_graph::fast_hasher::fast_hash_map;
use ffdec_graph::ir::resolve_pops::promote_unpopped_pushes;
use ffdec_graph::ir::resolve_pops::resolve_pops_after_exit_ifs;
use ffdec_graph::ir::resolve_pops_tree::resolve_pops_tree;
use ffdec_graph::item_arena::alloc_current;

use super::to_graph_target_items_inputs::{
    InjectIrDeclarationsInputs, ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use super::to_graph_target_items_phases::{
    BoundaryOut, post_translate_boundary, promote_and_finish_traits, run_final_process_phase,
    structure_and_passes,
};

impl Avm2CodeToGraphExt for Avm2Code {
    /// Java `toGraphTargetItems`, returning the
    /// structured IR body (the cutover happens inside this fn).
    fn to_graph_target_items(
        &mut self,
        inputs: &ToGraphTargetItemsInputs,
        outputs: &mut ToGraphTargetItemsOutputs,
    ) -> Body {
        let args = inputs;
        let (constants, local_regs, local_reg_types) =
            super::to_graph_target_items_init::init_local_regs(
                self,
                &args.abc,
                args.method_index,
                &args.used_deobfuscations,
            );
        let reg_count = self.get_register_count();
        let code_cell = Rc::new(RefCell::new(self.dup()));
        // Java passes the same localRegs/localRegTypes
        // maps to both attempts; share the cells here.
        let local_regs_cell = Rc::new(RefCell::new(local_regs));
        let local_reg_types_cell = Rc::new(RefCell::new(local_reg_types));
        let (items, final_data) = Self::translate_items(
            args,
            outputs,
            &code_cell,
            &local_regs_cell,
            &local_reg_types_cell,
        );
        let BoundaryOut {
            mut stmts,
            mut final_data,
            local_data,
            conversion_dup_reads,
            conversion_expr_addrs,
        } = post_translate_boundary(args, outputs, &constants, items, final_data);
        resolve_pops_after_exit_ifs(&mut stmts);
        resolve_pops_tree(&mut stmts);
        promote_unpopped_pushes(&mut stmts, false);
        run_final_process_phase(
            &mut stmts,
            &mut final_data,
            &conversion_expr_addrs,
            &code_cell,
            &args.abc,
        );
        drop(final_data);
        let (pre_visible_reads, temp_declarations) = structure_and_passes(&mut stmts);
        let mut stmts = promote_and_finish_traits(
            stmts,
            args,
            outputs,
            &constants,
            &local_data.shared,
            &local_data.state,
        );
        if stmts.is_empty()
            && (args.initializer_type == TRAIT_CLASS_INITIALIZER
                || args.initializer_type == TRAIT_SCRIPT_INITIALIZER)
        {
            return Body {
                stmts,
                dialect: Dialect::As3,
                temp_declarations,
            };
        }
        if let Some(body_ref) = &args.body {
            inject_ir_declarations(InjectIrDeclarationsInputs {
                stmts: &mut stmts,
                abc: &args.abc,
                body: body_ref,
                method_index: args.method_index,
                constants: &constants,
                used_deobfuscations: &args.used_deobfuscations,
                local_reg_names: &args.local_reg_names,
                reg_count,
            });
        }
        // Script/class promotion may have moved a temp's
        // only readers into trait-slot-const values,
        // orphaning its top-level declaration; sweep those
        // orphans (regular method bodies are never
        // recounted, matching the legacy order).
        if args.initializer_type == TRAIT_CLASS_INITIALIZER
            || args.initializer_type == TRAIT_SCRIPT_INITIALIZER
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

    /// Runs graph translation with the second-pass retry.
    fn translate_items(
        args: &ToGraphTargetItemsInputs,
        outputs: &ToGraphTargetItemsOutputs,
        code_cell: &Rc<RefCell<Avm2Code>>,
        local_regs_cell: &Rc<RefCell<FastHashMap<i32, ItemId>>>,
        local_reg_types_cell: &Rc<RefCell<FastHashMap<i32, ItemId>>>,
    ) -> (Vec<Stmt>, Option<FinalProcessLocalData>) {
        let translate = |second_pass| {
            translate_via_graph(TranslateViaGraphInputs {
                used_deobfuscations: args.used_deobfuscations.clone(),
                swf_version: args.swf_version,
                second_pass_data: second_pass,
                call_stack: args.call_stack.clone(),
                abc_index: args.abc_index.clone(),
                path: args.path,
                code: code_cell.clone(),
                abc: args.abc.clone(),
                body: args.body.clone(),
                is_static: args.is_static,
                script_index: args.script_index,
                class_index: args.class_index,
                local_regs: local_regs_cell.clone(),
                scope_stack: args.scope_stack.clone(),
                local_reg_names: args.local_reg_names.clone(),
                local_reg_types: local_reg_types_cell.clone(),
                fully_qualified_names: args.fully_qualified_names.clone(),
                static_operation: args.static_operation,
                local_reg_assignment_ips: args.local_reg_assignment_ips.clone(),
                this_has_default_to_primitive: args.this_has_default_to_primitive,
                seen_methods: outputs.seen_methods.clone(),
            })
        };
        let (items, final_data) = match translate(None) {
            Ok(pair) => pair,
            Err(second_pass) => translate(Some(second_pass.get_data().clone())).unwrap_or_default(),
        };

        (items, final_data)
    }
}

/// Parameter-seeded declaration injection + type
/// unification (Java declarations tail of
/// `toGraphTargetItems`; legacy port in
/// `to_graph_items_declarations.rs`, IR ports in
/// `inject_ir*`).
fn inject_ir_declarations(args: InjectIrDeclarationsInputs) {
    let InjectIrDeclarationsInputs {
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
    let param_ty = |param_type: u32| -> Option<ffdec_graph::ir::TypeExpr> {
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
    let seed =
        |reg: i32, ty: Option<ffdec_graph::ir::TypeExpr>, declared: &mut DeclaredRegisters| {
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
