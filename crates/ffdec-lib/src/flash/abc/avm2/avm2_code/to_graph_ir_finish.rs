// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR script/class tail of `toGraphTargetItems`
//! (Java tail segment; legacy port in
//! `to_graph_items_script.rs`): command matching by
//! structural equality, trait-slot-const replacement,
//! unused-setlocal replacement, package grouping, and
//! the ReturnVoid/InitProperty filter. Trailing trims
//! and `moveSuperOutOfEarlyReturn` live here too.

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::TraitKey;
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_CLASS_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::ir::query;
use crate::ir::{ExprKind, ExprRef, Stmt, UnOp};

use super::to_graph_ir_tail::group_script_packages;

/// Reconstructs the trait from its key (metadata is not
/// keyed; see `TraitKey`).
fn trait_from_key(key: &TraitKey) -> Trait {
    Trait {
        name: key.name_index,
        kind: key.kind,
        slot_or_disp: key.slot_or_disp,
        type_or_target: key.type_or_target,
        value: key.value,
        value_kind: key.value_kind,
        metadata: None,
    }
}

/// Position of a trait key in an init-traits list.
fn init_trait_index(init_traits: Option<&[Trait]>, key: &TraitKey) -> i32 {
    let Some(traits) = init_traits else {
        return -1;
    };
    traits
        .iter()
        .position(|trait_| TraitKey::of(trait_) == *key)
        .map_or(-1, |pos| i32::try_from(pos).unwrap_or(-1))
}

/// Java script/class-initializer tail (conversion,
/// grouping, rebuild) over IR statements.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "Java tail segment over the shared toGraphTargetItems locals"
)]
pub fn finish_trait_list_ir(
    mut list: Vec<Stmt>,
    initializer_type: i32,
    is_static: bool,
    script_index: i32,
    class_index: i32,
    method_index: i32,
    abc: &Rc<Abc>,
    assigned_snapshot: &[(TraitKey, AssignedValueIr)],
    init_traits: Option<&[Trait]>,
    script_local_initializers: &[Stmt],
) -> Vec<Stmt> {
    if initializer_type != TRAIT_CLASS_INITIALIZER && initializer_type != TRAIT_SCRIPT_INITIALIZER {
        return list;
    }
    let constants = Avm2ConstantPool::new(abc.clone());
    // Command -> assigned/trait mappings by structural
    // match (Java IdentityHashMap; IR equality).
    let mut command_entries: Vec<(Stmt, TraitKey, AssignedValueIr)> = Vec::new();
    for (key, asv) in assigned_snapshot {
        if let Some(traits) = init_traits
            && !traits.iter().any(|t| TraitKey::of(t) == *key)
        {
            continue;
        }
        if let Some(command) = &asv.command {
            command_entries.push((
                command.clone(),
                key.clone(),
                AssignedValueIr::new(
                    asv.command.clone(),
                    asv.value.clone(),
                    asv.initializer,
                    asv.method,
                ),
            ));
        } else {
            let script_init_method = abc
                .scripts
                .get(usize::try_from(script_index).unwrap_or(usize::MAX))
                .map_or(0, |script| i32::try_from(script.init_method).unwrap_or(0));
            list.push(Stmt::TraitSlotConst {
                trait_: trait_from_key(key),
                value: Some(asv.value.clone()),
                is_static: true,
                script_index,
                class_index,
                initializer: TRAIT_SCRIPT_INITIALIZER,
                method_index: script_init_method,
                trait_index: init_trait_index(init_traits, key),
                fqn_snapshot: None,
            });
        }
    }

    let mut i = 0usize;
    while i < list.len() {
        let matched = command_entries
            .iter()
            .find(|(command, _, _)| *command == list[i])
            .map(|(_, key, asv)| {
                (
                    key.clone(),
                    AssignedValueIr::new(
                        asv.command.clone(),
                        asv.value.clone(),
                        asv.initializer,
                        asv.method,
                    ),
                )
            });
        if let Some((key, asv)) = matched {
            let trait_name_index = i32::try_from(key.name_index).unwrap_or(0);
            let ns_kind = constants.multiname_simple_namespace_kind(trait_name_index);
            if class_index == -1
                && (ns_kind == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE
                    || ns_kind
                        == crate::flash::abc::avm2::avm2_constant_pool::KIND_PACKAGE_INTERNAL)
            {
                list.remove(i);
                continue;
            }
            list[i] = Stmt::TraitSlotConst {
                trait_: trait_from_key(&key),
                value: Some(asv.value.clone()),
                is_static,
                script_index,
                class_index,
                initializer: initializer_type,
                method_index,
                trait_index: init_trait_index(init_traits, &key),
                fqn_snapshot: None,
            };
        }
        i += 1;
    }

    if initializer_type == TRAIT_SCRIPT_INITIALIZER {
        let used_registers = script_used_registers(&list, script_local_initializers);
        replace_unused_setlocals(&mut list, &used_registers);
        group_script_packages(&mut list, &constants, init_traits);
    }

    list.retain(|item| {
        if matches!(item, Stmt::Return(None)) {
            return false;
        }
        if !is_init_property_stmt(item) {
            return true;
        }
        script_local_initializers.contains(item)
    });
    list
}

/// Whether a statement is an init-property assignment.
fn is_init_property_stmt(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Expr(e) => matches!(
            &e.kind,
            ExprKind::Assign {
                init_property: true,
                ..
            }
        ),
        _ => false,
    }
}

/// Registers read by script-local initializers.
fn script_used_registers(list: &[Stmt], script_local_initializers: &[Stmt]) -> HashSet<i32> {
    let mut used: HashSet<i32> = HashSet::new();
    if script_local_initializers.is_empty() {
        return used;
    }
    for stmt in list {
        collect_used_registers_stmt(stmt, &mut used);
    }
    used
}

fn collect_used_registers_stmt(stmt: &Stmt, used: &mut HashSet<i32>) {
    for e in stmt.direct_exprs() {
        collect_used_registers_expr(&e, used);
    }
    for sub in stmt.subs() {
        for s in sub {
            collect_used_registers_stmt(s, used);
        }
    }
}

fn collect_used_registers_expr(expr: &ExprRef, used: &mut HashSet<i32>) {
    match &expr.kind {
        ExprKind::Local { reg, .. } => {
            used.insert(*reg);
            if let ExprKind::Local {
                computed: Some(computed),
                ..
            } = &expr.kind
            {
                collect_used_registers_expr(computed, used);
            }
            return;
        }
        ExprKind::Unary {
            op: UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec,
            operand,
            ..
        } => {
            if let ExprKind::Local { reg, .. } = &operand.kind {
                used.insert(*reg);
            }
        }
        _ => {}
    }
    for child in query::children(expr) {
        collect_used_registers_expr(&child, used);
    }
}

/// Setlocals to unused registers become their values
/// (recursing into blocks).
fn replace_unused_setlocals(list: &mut [Stmt], used: &HashSet<i32>) {
    for item in list.iter_mut() {
        let replacement = match item {
            Stmt::AssignLocal { reg, value, .. } if !used.contains(reg) => value.clone(),
            Stmt::Expr(e) => {
                if let ExprKind::AssignLocal { reg, value, .. } = &e.kind
                    && !used.contains(reg)
                {
                    value.clone()
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(value) = replacement {
            *item = Stmt::Expr(value);
        }
        for sub in item.subs_mut() {
            replace_unused_setlocals(sub, used);
        }
    }
}
