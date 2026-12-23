// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR trait-initializer promotion loop of
//! `AVM2Code.toGraphTargetItems` (Java `loopi:`;
//! legacy port in `to_graph_items_promote.rs`):
//! registers slot/const initializer values from the
//! structured statement list into the IR assigned-value
//! store. Multiname matching ports by resolved name
//! string (the IR retains names, not pool indices).

use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2ItemInputs;
use crate::graph::graph_target_item::GraphTargetItem;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::TraitKey;

use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::ir::{Expr, ExprKind, ExprRef, Stmt};

/// Puts an IR assigned value (replace-or-push, Java
/// `ConvertData.putAssignedValue`).
pub(super) fn put_assigned(
    assigned: &mut Vec<(TraitKey, AssignedValueIr)>,
    key: TraitKey,
    value: AssignedValueIr,
) {
    if let Some(existing) = assigned
        .iter_mut()
        .find(|(existing_key, _)| *existing_key == key)
    {
        existing.1 = value;
    } else {
        assigned.push((key, value));
    }
}

/// Trait name via the pool (deobfuscated like the
/// legacy trait-entry names).
pub(super) fn trait_name<S: std::hash::BuildHasher + Clone>(
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String, S>,
    trait_: &Trait,
) -> String {
    constants.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        used_deobfuscations,
        &[],
        true,
        true,
    )
}

/// Assignment parts of a statement (set-slot /
/// set-property / init-property forms).
pub(super) fn assign_parts(stmt: &Stmt) -> Option<(ExprRef, Option<ExprRef>, bool)> {
    match stmt {
        Stmt::Assign { target, value, .. } => Some((target.clone(), value.clone(), false)),
        Stmt::Expr(e) => {
            if let ExprKind::Assign {
                target,
                value,
                init_property,
                ..
            } = &e.kind
            {
                Some((target.clone(), value.clone(), *init_property))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Rebuilds a statement with a new assigned value.
pub(super) fn with_value(stmt: &Stmt, value: ExprRef) -> Stmt {
    match stmt {
        Stmt::Assign {
            target,
            compound,
            ty,
            declared,
            ..
        } => Stmt::Assign {
            target: target.clone(),
            value: Some(value),
            compound: compound.clone(),
            ty: ty.clone(),
            declared: *declared,
        },
        Stmt::Expr(e) => {
            if let ExprKind::Assign {
                target,
                compound,
                ty,
                declared_ty,
                init_property,
                ..
            } = &e.kind
            {
                Stmt::Expr(Expr::at(
                    ExprKind::Assign {
                        target: target.clone(),
                        value: Some(value),
                        compound: compound.clone(),
                        ty: ty.clone(),
                        declared_ty: declared_ty.clone(),
                        init_property: *init_property,
                    },
                    e.line,
                ))
            } else {
                stmt.clone()
            }
        }
        other => other.clone(),
    }
}

/// Renames a `NewFunction` value and re-renders its
/// display from a reconstructed legacy item.
#[must_use]
pub fn rename_function_ref(
    value: &ExprRef,
    new_name: &str,
    abc: &Rc<Abc>,
    shared: &SharedContext,
    state: &RenderState,
) -> Option<ExprRef> {
    let ExprKind::FunctionRef {
        method_index,
        script_index,
        class_index,
        is_static,
        path,
        ..
    } = &value.kind
    else {
        return None;
    };
    let item = NewFunctionAvm2Item::new(
        *method_index,
        None,
        &NewFunctionAvm2ItemInputs {
            instruction: None,
            line_start_ins: None,
            function_name: new_name.to_string(),
            path: path.to_string(),
            is_static: *is_static,
            script_index: *script_index,
            class_index: *class_index,
            abc: abc.clone(),
        },
    );
    let rendered = item.tokens(shared, state).render_as3();
    Some(Expr::at(
        ExprKind::FunctionRef {
            display: Rc::from(rendered.as_str()),
            name: Rc::from(new_name),
            method_index: *method_index,
            script_index: *script_index,
            class_index: *class_index,
            is_static: *is_static,
            path: path.clone(),
        },
        value.line,
    ))
}
