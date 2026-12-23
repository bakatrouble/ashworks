// SPDX-License-Identifier: LGPL-3.0-or-later
//! Forward-reference scan helpers for the IR trait
//! promotion loop (`to_graph_ir_promote.rs`): value-tree
//! walks and uninitialized-instance-slot name collection
//! (Java `collectUninitializedInstanceSlots` /
//! `refersToUninitializedInstanceSlot` name forms).

use std::collections::HashSet;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::is_slot_const_trait;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::TraitKey;
use crate::ir::query;
use crate::ir::{ExprKind, ExprRef, Stmt, UnOp};

/// Whether the IR assigned store already holds `key`.
pub(super) fn has_assigned(assigned: &[(TraitKey, AssignedValueIr)], key: &TraitKey) -> bool {
    assigned.iter().any(|(existing, _)| existing == key)
}

/// Whether an expression is the new-activation stand-in.
pub(super) fn is_new_activation(expr: &ExprRef) -> bool {
    matches!(&expr.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "NewActivationAvm2Item")
}

/// Whether a statement is a store-new-activation item.
pub(super) fn is_store_new_activation(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Expr(e) => {
            matches!(&e.kind, ExprKind::Opaque { name, .. } if name.as_ref() == "StoreNewActivationAvm2Item")
        }
        Stmt::Text(text, _) => text.is_empty() || text.contains("§§newactivation"),
        _ => false,
    }
}

/// Whether a statement is a set-local (statement or
/// expression form).
pub(super) fn is_set_local_stmt(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::AssignLocal { .. })
        || matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::AssignLocal { .. }))
}

/// Whether a statement carries a declaration form.
pub(super) fn is_declaration_stmt(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::AssignLocal { declared, .. } | Stmt::Assign { declared, .. } => *declared,
        Stmt::Expr(e) => matches!(
            &e.kind,
            ExprKind::AssignLocal {
                declared_ty: Some(_),
                ..
            } | ExprKind::Assign {
                declared_ty: Some(_),
                ..
            }
        ),
        _ => false,
    }
}

/// All expressions in a tree, root first (legacy
/// `getAllSubItemsRecursively` order approximation:
/// preorder over IR children).
pub(super) fn expr_tree(expr: &ExprRef, out: &mut Vec<ExprRef>) {
    let mut visited: HashSet<usize> = HashSet::new();
    collect_expr_tree_nodes(expr, out, &mut visited);
}

fn collect_expr_tree_nodes(expr: &ExprRef, out: &mut Vec<ExprRef>, visited: &mut HashSet<usize>) {
    // Shared subtrees (dup DAGs) walk once per distinct
    // node, mirroring legacy identity-visited walks.
    let key = std::rc::Rc::as_ptr(expr).cast::<()>() as usize;
    if !visited.insert(key) {
        return;
    }
    out.push(expr.clone());
    if matches!(expr.kind, ExprKind::Local { .. }) {
        if let ExprKind::Local {
            computed: Some(computed),
            ..
        } = &expr.kind
        {
            collect_expr_tree_nodes(computed, out, visited);
        }
        return;
    }
    for child in query::children(expr) {
        collect_expr_tree_nodes(&child, out, visited);
    }
}

/// Java `isMethodLocalItem` over IR expressions.
fn is_method_local_expr(expr: &ExprRef) -> bool {
    match &expr.kind {
        ExprKind::Local { .. } | ExprKind::AssignLocal { .. } | ExprKind::Temp { .. } => true,
        ExprKind::Unary {
            op: UnOp::PreInc | UnOp::PreDec | UnOp::PostInc | UnOp::PostDec,
            operand,
            ..
        } => matches!(operand.kind, ExprKind::Local { .. }),
        ExprKind::Opaque { name, .. } => name.as_ref() == "NewActivationAvm2Item",
        _ => false,
    }
}

/// Uninitialized instance slot names (multiname indices
/// and inner name indices resolved to name strings).
pub(super) fn collect_uninitialized_instance_slot_names<
    S1: std::hash::BuildHasher + Clone,
    S2: std::hash::BuildHasher,
>(
    _abc: &Abc,
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String, S1>,
    traits: &[Trait],
    assigned: &[(TraitKey, AssignedValueIr)],
    out_names: &mut HashSet<String, S2>,
) {
    for trait_ in traits {
        if !is_slot_const_trait(trait_) {
            continue;
        }
        if has_assigned(assigned, &TraitKey::of(trait_)) {
            continue;
        }
        if trait_.value_kind != 0 {
            continue;
        }
        if trait_.name > 0 {
            let name_index = i32::try_from(trait_.name).unwrap_or(0);
            out_names.insert(constants.multiname_get_name(
                name_index,
                used_deobfuscations,
                &[],
                true,
                true,
            ));
        }
    }
}

/// Inherited uninitialized instance slot names
/// (same-ABC superclass walk).
pub(super) fn collect_uninitialized_inherited_names<
    S1: std::hash::BuildHasher + Clone,
    S2: std::hash::BuildHasher,
>(
    abc: &Abc,
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String, S1>,
    class_index: i32,
    assigned: &[(TraitKey, AssignedValueIr)],
    out_names: &mut HashSet<String, S2>,
) {
    if class_index < 0 || usize::try_from(class_index).unwrap_or(usize::MAX) >= abc.instances.len()
    {
        return;
    }
    let mut visited: HashSet<i32> = HashSet::new();
    let mut walk_class_index = class_index;
    loop {
        let walk_usize = usize::try_from(walk_class_index).unwrap_or(usize::MAX);
        if walk_class_index < 0
            || walk_usize >= abc.instances.len()
            || !visited.insert(walk_class_index)
        {
            break;
        }
        let instance = &abc.instances[walk_usize];
        if walk_class_index != class_index {
            collect_uninitialized_instance_slot_names(
                abc,
                constants,
                used_deobfuscations,
                &instance.traits,
                assigned,
                out_names,
            );
        }
        if instance.super_name == 0 {
            break;
        }
        let super_multiname = abc
            .pool
            .multinames
            .get(usize::try_from(instance.super_name).unwrap_or(usize::MAX));
        let mut parent_class_index = -1;
        for (ci, candidate) in abc.instances.iter().enumerate() {
            let candidate_multiname = abc
                .pool
                .multinames
                .get(usize::try_from(candidate.name).unwrap_or(usize::MAX));
            if candidate_multiname.is_some() && candidate_multiname == super_multiname {
                parent_class_index = i32::try_from(ci).unwrap_or(-1);
                break;
            }
        }
        if parent_class_index < 0 {
            break;
        }
        walk_class_index = parent_class_index;
    }
}

/// Whether any expression in the tree is a method-local
/// item (Java `isMethodLocalItem` over sub-items).
pub(super) fn tree_has_method_local(value: &ExprRef) -> bool {
    let mut tree = Vec::new();
    expr_tree(value, &mut tree);
    tree.iter().any(is_method_local_expr)
}

/// Whether an initializer value tree bails promotion
/// (instance-initializer forward-reference scan).
pub(super) fn tree_bails(
    value: &ExprRef,
    later_names: &[String],
    activation_names: &[String],
    uninit_names: &HashSet<String>,
) -> bool {
    let mut tree = Vec::new();
    expr_tree(value, &mut tree);
    for node in &tree {
        match &node.kind {
            ExprKind::Member {
                base,
                eval_name: Some(name),
                ..
            } => {
                if later_names.iter().any(|n| n == name.as_ref())
                    || activation_names.iter().any(|n| n == name.as_ref())
                    || uninit_names.contains(name.as_ref())
                    || base.as_ref().is_some_and(is_new_activation)
                {
                    return true;
                }
            }
            ExprKind::GetLex { raw, .. } => {
                if later_names.iter().any(|n| n == raw.as_ref())
                    || activation_names.iter().any(|n| n == raw.as_ref())
                    || uninit_names.contains(raw.as_ref())
                {
                    return true;
                }
            }
            ExprKind::Slot {
                slot_object: Some(object),
                ..
            } if is_new_activation(object) => return true,
            ExprKind::Local { .. } => return true,
            _ => {}
        }
    }
    false
}
