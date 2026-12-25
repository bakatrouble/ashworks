// SPDX-License-Identifier: LGPL-3.0-or-later
//! HasNext-if conversion for bodies that open with the dup'd
//! temp of a `nextname`/`nextvalue` result (`dup; setlocal`):
//! the temp pair is consumed like `checkEnumerationLoop` does
//! for while loops (`AVM2Graph.java:2656`), so the `if` becomes
//! the for-in / for-each-in it was compiled from.

use crate::ir::final_process::avm2::enumeration_direct::{DirectOutcome, direct_next_parts};
use crate::ir::{BinOp, Expr, ExprKind, Stmt};

/// Rewrite `list[i]` (`if (hasnext(obj, idx)) { <temp next pair> … }`)
/// into a for-in item. `false` leaves the list untouched.
pub(super) fn rewrite(list: &mut [Stmt], i: usize) -> bool {
    let Stmt::If {
        cond, then_, els, ..
    } = &mut list[i]
    else {
        return false;
    };
    let ExprKind::HasNext {
        obj: Some(obj),
        index: Some(index),
    } = &cond.kind
    else {
        return false;
    };
    if !els.is_empty()
        || !matches!(
            then_.first(),
            Some(Stmt::TempAssign { .. } | Stmt::TempDecl { .. })
        )
    {
        return false;
    }
    let (obj, index) = (obj.clone(), index.clone());
    let mut body = then_.clone();
    let DirectOutcome::Direct(parts) = direct_next_parts(&mut body, &obj, &index) else {
        return false;
    };
    let in_expr = Expr::new(ExprKind::Binary {
        op: BinOp::In,
        left: parts.var_name,
        right: obj,
        coerce_left: None,
        coerce_right: None,
    });
    list[i] = Stmt::ForIn {
        each: parts.is_value,
        expr: in_expr,
        body,
        label: None,
        loop_id: 0,
    };
    true
}
