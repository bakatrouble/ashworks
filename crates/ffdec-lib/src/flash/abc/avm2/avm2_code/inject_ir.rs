// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR port of `injectDeclarations` (`AVM2Code.java`
//! 2393-2732; legacy ports in `inject_declarations.rs`,
//! `inject_begin_declarations.rs`,
//! `inject_declaration_handlers.rs`): declaration
//! wrapping of assignment statements/expressions in the
//! structured IR tree, in the legacy snapshot order
//! (current item first, then `visitRecursivelyNoBlock`
//! descendants; block-subs recursion after, including
//! the post-insertion block check quirk). Snapshot
//! processing lives in `inject_ir_snap.rs`; the level-0
//! begin block and type unification in
//! `inject_ir_begin.rs`.

use crate::flash::abc::avm2::avm2_code::inject_ir_snap::ProcessSnapInputs;
use std::collections::HashSet;

use ash_abc_core::structured::{MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::is_slot_const_trait;
use crate::ir::{ExprRef, Stmt};

use super::inject_declare_ir::DeclaredRegisters;
use super::inject_handlers_ir::{DeclaredSlotIr, ListCtx, handle_for_in_object_ir};
use super::inject_ir_begin::begin_declarations_ir;
use super::inject_ir_snap::{
    Snap, collect_children_of_expr, collect_from_stmt, is_block_ir, process_snap,
};

/// Shared inject-walk registries.
pub struct InjectState<'a> {
    /// Used deobfuscations (name resolution).
    pub used_deobfuscations: &'a HashSet<String>,
    /// Declared registers by index.
    pub declared_registers: DeclaredRegisters,
    /// Declared slots.
    pub declared_slots: Vec<DeclaredSlotIr>,
    /// Declared property names.
    pub declared_properties: Vec<String>,
    /// Constant pool.
    pub constants: &'a Avm2ConstantPool,
}

impl<'a> InjectState<'a> {
    /// New state over registries (declared registers are
    /// seeded by the caller with parameter declarations).
    #[must_use]
    pub fn new(
        used_deobfuscations: &'a HashSet<String>,
        constants: &'a Avm2ConstantPool,
        declared_registers: DeclaredRegisters,
    ) -> Self {
        Self {
            used_deobfuscations,
            declared_registers,
            declared_slots: Vec::new(),
            declared_properties: Vec::new(),
            constants,
        }
    }
}

/// Injects declarations (Java `injectDeclarations`).
pub fn inject_declarations_ir(
    state: &mut InjectState<'_>,
    level: i32,
    param_names: &[String],
    items: &mut Vec<Stmt>,
    minreg: i32,
    body: &MethodBody,
) {
    let mut trait_entries: Vec<(String, Trait)> = Vec::new();
    for trait_ in &body.traits {
        if is_slot_const_trait(trait_) {
            let name_index = i32::try_from(trait_.name).unwrap_or(i32::MAX);
            // Printable form (dont_deobfuscate = false) to
            // match converter-captured slot/member displays
            // (legacy internal keys were raw; displays here
            // are captured printable, so lookup keys must be
            // printable too — section-sign names otherwise
            // miss their trait types).
            let body_trait_name = state.constants.multiname_get_name(
                name_index,
                state.used_deobfuscations,
                &[],
                false,
                true,
            );
            trait_entries.push((body_trait_name, trait_.clone()));
        }
    }
    let trait_names: Vec<String> = trait_entries.iter().map(|(name, _)| name.clone()).collect();
    if level == 0 {
        begin_declarations_ir(state, param_names, items, &trait_entries, &trait_names);
    }
    inject_walk_stmts(state, param_names, items, minreg, &trait_entries);
}

fn inject_walk_stmts(
    state: &mut InjectState<'_>,
    param_names: &[String],
    items: &mut Vec<Stmt>,
    minreg: i32,
    trait_entries: &[(String, Trait)],
) {
    let mut i = 0usize;
    while i < items.len() {
        // For init commands declare their registers before
        // the loop snapshot (legacy firstCommands walk).
        if let Stmt::For { init, .. } = &mut items[i] {
            let mut init_exprs = std::mem::take(init);
            inject_walk_exprs(state, param_names, &mut init_exprs, minreg, trait_entries);
            if let Stmt::For { init, .. } = &mut items[i] {
                *init = init_exprs;
            }
        }
        handle_for_in_object_ir(&mut items[i], minreg, &mut state.declared_registers);

        let mut snapshot: Vec<Snap> = vec![Snap::Stmt(items[i].clone())];
        let mut visited: HashSet<usize> = HashSet::new();
        collect_from_stmt(&items[i], false, &mut snapshot, &mut visited);
        let mut inserted = 0usize;
        for (position, snap) in snapshot.iter().enumerate() {
            process_snap(
                ProcessSnapInputs {
                    snap,
                    is_current: position == 0,
                    index: i,
                    ctx: &mut ListCtx::Stmts(items),
                    inserted: &mut inserted,
                    param_names,
                    trait_entries,
                    minreg,
                },
                state,
            );
        }

        if is_block_ir(&items[i]) {
            // Legacy subs order: first/init lists, body
            // subs, final/step lists.
            if let Stmt::For { init, .. } = &mut items[i] {
                inject_walk_exprs(state, param_names, init, minreg, trait_entries);
            }
            let mut sub_index = 0usize;
            loop {
                let subs_len = items[i].subs().len();
                if sub_index >= subs_len {
                    break;
                }
                {
                    let mut subs = items[i].subs_mut();
                    inject_walk_stmts(state, param_names, subs[sub_index], minreg, trait_entries);
                }
                sub_index += 1;
            }
            if let Stmt::For { step, .. } = &mut items[i] {
                inject_walk_exprs(state, param_names, step, minreg, trait_entries);
            }
        }
        i += 1 + inserted;
    }
}

fn inject_walk_exprs(
    state: &mut InjectState<'_>,
    param_names: &[String],
    exprs: &mut Vec<ExprRef>,
    minreg: i32,
    trait_entries: &[(String, Trait)],
) {
    let mut i = 0usize;
    while i < exprs.len() {
        let mut snapshot: Vec<Snap> = vec![Snap::Expr(exprs[i].clone())];
        let mut visited: HashSet<usize> = HashSet::new();
        collect_children_of_expr(&exprs[i], &mut snapshot, &mut visited);
        let mut inserted = 0usize;
        for (position, snap) in snapshot.iter().enumerate() {
            process_snap(
                ProcessSnapInputs {
                    snap,
                    is_current: position == 0,
                    index: i,
                    ctx: &mut ListCtx::Exprs(exprs),
                    inserted: &mut inserted,
                    param_names,
                    trait_entries,
                    minreg,
                },
                state,
            );
        }
        i += 1 + inserted;
    }
}
