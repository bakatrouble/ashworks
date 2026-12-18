// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement printer helpers (split of `print_stmt.rs`).

use crate::flash::helpers::graph_text_writer::GraphTextWriter;

use super::names::PrintCtx;
use super::print_expr::{print_expr, print_expr_bool};
use super::print_stmt::{print_block, print_stmt_semicoloned};
use super::{ExprKind, Stmt};

pub(super) fn print_loop_label(writer: &mut GraphTextWriter, label: Option<i64>) {
    if let Some(id) = label {
        writer.append("loop");
        writer.append_long(id);
        writer.append(":");
        writer.new_line();
    }
}

pub(super) fn print_cond_list(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    cond: &[super::ExprRef],
) {
    let mut first = true;
    let last = cond.len().saturating_sub(1);
    for (i, item) in cond.iter().enumerate() {
        if matches!(item.kind, ExprKind::Empty) {
            continue;
        }
        if !first {
            writer.append(", ");
        }
        first = false;
        if i == last {
            print_expr_bool(ctx, writer, item);
        } else {
            print_expr(ctx, writer, item);
        }
    }
}

pub(super) fn print_expr_list(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    items: &[super::ExprRef],
    sep: &str,
) {
    let mut printed = 0;
    for item in items {
        if matches!(item.kind, ExprKind::Empty) {
            continue;
        }
        if printed > 0 {
            writer.append(sep);
        }
        print_expr(ctx, writer, item);
        printed += 1;
    }
}

pub(super) fn print_if(
    ctx: &PrintCtx,
    writer: &mut GraphTextWriter,
    cond: &super::ExprRef,
    then_: &[Stmt],
    els: &[Stmt],
) {
    writer.append("if(");
    print_expr_bool(ctx, writer, cond);
    writer.append(")");
    print_block(ctx, writer, then_);
    if !els.is_empty() {
        writer.append(" ");
        writer.append("else");
        if els.len() == 1 && matches!(els[0], Stmt::If { .. }) {
            writer.append(" ");
            print_stmt_semicoloned(ctx, writer, &els[0]);
        } else {
            print_block(ctx, writer, els);
        }
    }
}
