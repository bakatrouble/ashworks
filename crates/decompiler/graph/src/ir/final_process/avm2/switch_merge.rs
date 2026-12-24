// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helpers of the switch-merge segment
//! ([`super::switch`]): integer case values, no-case
//! expression computation, loop-id read, and mapping
//! value removal over the flattened switch view.

use crate::ir::{ExprKind, Lit, Stmt};

use super::ExprRef;
use super::switch::FlatSwitch;

/// Integer value of a case/push expression (Java
/// `intValue()` over integer items; IR literals).
pub(super) fn int_value_of(expr: &ExprRef) -> Option<i32> {
    match &expr.kind {
        ExprKind::Lit(Lit::Int(v, _, _)) => Some(*v),
        _ => None,
    }
}

/// No-case expressions of the switch merge; `None`
/// skips the pair.
pub(super) fn merge_switch_no_case(
    this: &FlatSwitch,
    expressions_map: &[(i32, ExprRef)],
) -> Option<Vec<i32>> {
    let mut this_expressions: Vec<i32> = Vec::new();
    for case_value in &this.values {
        if matches!(case_value.kind, ExprKind::Default) {
            continue;
        }
        let cv = int_value_of(case_value)?;
        this_expressions.push(cv);
    }
    let mut no_case_expressions: Vec<i32> = expressions_map
        .iter()
        .map(|(key, _)| *key)
        .filter(|key| !this_expressions.contains(key))
        .collect();
    no_case_expressions.sort_unstable();
    Some(no_case_expressions)
}

pub(super) fn prev_loop_id_of(stmt: &Stmt) -> i64 {
    match stmt {
        Stmt::Switch { loop_id, .. } => *loop_id,
        _ => 0,
    }
}

/// Java `SwitchItem.removeValue`; out-of-range
/// indexes and case indexes are no-ops.
pub(super) fn remove_value(flat: &mut FlatSwitch, index: usize) {
    let Some(&m) = flat
        .mapping
        .get(index)
        .filter(|_| index < flat.values.len())
    else {
        return;
    };
    flat.values.remove(index);
    flat.mapping.remove(index);
    if flat.mapping.contains(&m) {
        return;
    }
    if let Ok(old_index) = usize::try_from(m)
        && old_index < flat.bodies.len()
    {
        flat.bodies.remove(old_index);
        for mapped in &mut flat.mapping {
            if *mapped > m {
                *mapped -= 1;
            }
        }
    }
}
