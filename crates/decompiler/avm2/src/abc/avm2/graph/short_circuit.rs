// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getShortCircuitRightSide` split of `AVM2Graph`
//! (layout split of `simple_hooks`): compound-free
//! temporary assignment short-circuit recognition.
//! Step-7 flip onto IR statements/expressions.

use ffdec_graph::GraphContext;
use ffdec_graph::eval_value::EcmaValue;
use ffdec_graph::ir::query::{const_ecma_value, has_side_effect};
use ffdec_graph::ir::{ExprKind, ExprRef, Stmt};
use ffdec_graph::loops::handle_loop::stmt_cond_expr;

use super::Avm2Graph;
use ffdec_graph::hooks::graph_hooks_base::base_get_short_circuit_right_side;

impl Avm2Graph {
    /// Java `getShortCircuitRightSide` body.
    pub(super) fn get_short_circuit_right_side_avm2(
        &self,
        graph: &GraphContext,
        commands: &[Stmt],
    ) -> Option<ExprRef> {
        let _ = self;
        if commands.len() == 3
            && matches!(commands[0], Stmt::Pop(..))
            && let Stmt::Push {
                value: Some(result_value),
                ..
            } = &commands[2]
            && let Stmt::AssignLocal {
                value: Some(assigned),
                compound_op: None,
                compound_value: None,
                ..
            } = &commands[1]
        {
            let mut result = result_value.clone();
            loop {
                match &result.kind {
                    ExprKind::Coerce { value, ty, .. } if ty.name.as_ref() == "*" => {
                        result = value.clone();
                    }
                    _ => break,
                }
            }
            if const_ecma_value(assigned).is_some()
                && const_ecma_value(&result).is_some()
                && !has_side_effect(assigned)
                && !has_side_effect(&result)
                && same_result_value(
                    const_ecma_value(assigned).as_ref(),
                    const_ecma_value(&result).as_ref(),
                )
            {
                // A compiler temporary can leave the
                // assigned constant on the stack
                // instead of duplicating the
                // assignment itself.
                return Some(stmt_cond_expr(&commands[1]));
            }
        }
        base_get_short_circuit_right_side(graph, commands)
    }
}

/// Java `sameValue` comparison: numeric results
/// compare by `Double.doubleToLongBits` (NaN
/// canonicalized, signed zero distinguished);
/// other results compare by equality.
fn same_result_value(left: Option<&EcmaValue>, right: Option<&EcmaValue>) -> bool {
    match (left, right) {
        (Some(EcmaValue::Number(a)), Some(EcmaValue::Number(b))) => {
            java_double_bits(*a) == java_double_bits(*b)
        }
        _ => left == right,
    }
}

fn java_double_bits(value: f64) -> u64 {
    if value.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        value.to_bits()
    }
}
