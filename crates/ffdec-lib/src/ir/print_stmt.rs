// SPDX-License-Identifier: LGPL-3.0-or-later
//! Statement printer (FLEX-275 S1; Java `appendBlock`/
//! `appendCommands` in `graph_target_item/helpers.rs`).
//!
//! Pure: loop labels were pre-assigned by the naming/
//! conversion pass (`While::label`…), so no nul-writer
//! label pass runs here. Semicolon rule is derived from
//! the statement kind (`Stmt::Expr` always terminates;
//! block-shaped statements follow each old item's
//! `needsSemicolon`).

use crate::flash::helpers::graph_text_writer::GraphTextWriter;

use super::names::PrintCtx;
use super::print_expr::{print_expr, print_expr_bool};
use super::print_expr_ops::{print_assign_tail, print_set_value};
use super::print_stmt2::{print_cond_list, print_expr_list, print_if, print_loop_label};
use super::shape::{self, Prec, WrapSide};
use super::{Body, ExprKind, Stmt};

/// Prints a whole body (command-list walk, no braces).
pub fn print_body(ctx: &PrintCtx, writer: &mut GraphTextWriter, body: &Body) {
    print_commands(ctx, writer, &body.stmts, false);
}

/// Prints a braced block (Java `appendBlock`).
pub fn print_block(ctx: &PrintCtx, writer: &mut GraphTextWriter, stmts: &[Stmt]) {
    print_commands(ctx, writer, stmts, true);
}

fn print_commands(ctx: &PrintCtx, writer: &mut GraphTextWriter, stmts: &[Stmt], as_block: bool) {
    if as_block {
        writer.start_block();
    }
    let mut first = true;
    for stmt in stmts {
        if stmt_is_empty(stmt) {
            continue;
        }
        if !first {
            writer.new_line();
        }
        first = false;
        print_stmt_semicoloned(ctx, writer, stmt);
    }
    if as_block {
        if !first {
            writer.new_line();
        }
        writer.end_block();
    }
}

fn stmt_is_empty(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Empty)
        || matches!(stmt, Stmt::Text(text, _) if text.is_empty())
        || matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::Empty))
}

/// `toStringSemicoloned` equivalent.
pub fn print_stmt_semicoloned(ctx: &PrintCtx, writer: &mut GraphTextWriter, stmt: &Stmt) {
    if let Stmt::Comment(text) = stmt {
        writer.append(" //");
        writer.append(text);
        return;
    }
    print_stmt(ctx, writer, stmt);
    if needs_semicolon(stmt) {
        writer.append(";");
    }
}

/// Whether the old item needed a semicolon.
#[must_use]
pub fn needs_semicolon(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Expr(_)
        | Stmt::AssignLocal { .. }
        | Stmt::Assign { .. }
        | Stmt::TempDecl { .. }
        | Stmt::TempAssign { .. }
        | Stmt::Return(_)
        | Stmt::Throw(_)
        | Stmt::Break { .. }
        | Stmt::Continue { .. }
        | Stmt::Push { .. }
        | Stmt::Pop(_)
        | Stmt::DoWhile { .. }
        | Stmt::Block(_) => true,
        // Old overrides returning false: If/While/For/Switch/
        // Try/With/Label/CommentItem.
        Stmt::If { .. }
        | Stmt::While { .. }
        | Stmt::For { .. }
        | Stmt::ForIn { .. }
        | Stmt::Switch { .. }
        | Stmt::Try { .. }
        | Stmt::With { .. }
        | Stmt::Label(_)
        | Stmt::Comment(_)
        | Stmt::Empty => false,
        Stmt::Text(_, semi) => *semi,
        Stmt::Goto { body, .. } => body.is_none(),
    }
}

/// Prints one statement without a trailing semicolon.
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single printer match over Stmt"
)]
pub fn print_stmt(ctx: &PrintCtx, writer: &mut GraphTextWriter, stmt: &Stmt) {
    match stmt {
        Stmt::Expr(expr) => print_expr(ctx, writer, expr),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => {
            writer.append(&ctx.reg_name(*reg));
            if !*hide_value {
                if let Some(op) = compound_op {
                    writer.append(" ");
                    writer.append(op);
                    writer.append("= ");
                    if let Some(v) = compound_value {
                        print_expr(ctx, writer, v);
                    }
                } else {
                    writer.append(" = ");
                    if let Some(v) = value {
                        print_set_value(ctx, writer, v, ty.as_ref());
                    }
                }
            }
        }
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
        } => {
            // SetSlot self-assignment suppression
            // (set_slot_avm2_item.rs appendTo): a slot
            // assigning its own rendered name prints
            // nothing.
            if compound.is_none()
                && let ExprKind::Slot { display, .. } = &target.kind
                && let Some(v) = value
            {
                let mut scratch = GraphTextWriter::new();
                print_expr(ctx, &mut scratch, v);
                if scratch.as_str() == display.as_ref() {
                    return;
                }
            }
            print_expr(ctx, writer, target);
            print_assign_tail(
                ctx,
                writer,
                value.as_ref(),
                compound.as_deref(),
                ty.as_ref(),
                true,
            );
        }
        Stmt::TempDecl { header, value } => {
            writer.append(header);
            super::print_expr::print_expr_try(ctx, writer, value, "", false);
        }
        Stmt::TempAssign { index, value } => {
            writer.append("_temp_");
            writer.append_int(*index);
            writer.append(" = ");
            if let Some(v) = value {
                print_expr(ctx, writer, v);
            }
        }
        Stmt::If { cond, then_, els } => print_if(ctx, writer, cond, then_, els),
        Stmt::While { cond, body, label } => {
            print_loop_label(writer, *label);
            writer.append("while(");
            print_cond_list(ctx, writer, cond);
            writer.append(")");
            print_block(ctx, writer, body);
        }
        Stmt::DoWhile { body, cond, label } => {
            print_loop_label(writer, *label);
            writer.append("do");
            print_block(ctx, writer, body);
            writer.new_line();
            writer.append("while(");
            print_cond_list(ctx, writer, cond);
            writer.append(")");
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            label,
        } => {
            print_loop_label(writer, *label);
            writer.append("for(");
            print_expr_list(ctx, writer, init, ",");
            writer.append("; ");
            print_expr_bool(ctx, writer, cond);
            writer.append("; ");
            print_expr_list(ctx, writer, step, ",");
            writer.append(")");
            print_block(ctx, writer, body);
        }
        Stmt::ForIn {
            each,
            expr,
            body,
            label,
        } => {
            print_loop_label(writer, *label);
            writer.append(if *each { "for each(" } else { "for(" });
            print_expr(ctx, writer, expr);
            writer.append(")");
            print_block(ctx, writer, body);
        }
        Stmt::Switch {
            scrutinee,
            cases,
            label,
        } => {
            print_loop_label(writer, *label);
            writer.append("switch(");
            print_expr(ctx, writer, scrutinee);
            writer.append(")");
            writer.start_block();
            for case in cases {
                for value in &case.values {
                    if !matches!(value.kind, ExprKind::Default) {
                        writer.append("case ");
                    }
                    print_expr(ctx, writer, value);
                    writer.append(":");
                    writer.new_line();
                }
                writer.indent();
                let mut first = true;
                for stmt in &case.body {
                    if stmt_is_empty(stmt) {
                        continue;
                    }
                    if !first {
                        writer.new_line();
                    }
                    first = false;
                    print_stmt_semicoloned(ctx, writer, stmt);
                }
                writer.unindent();
                if !case.body.is_empty() {
                    writer.new_line();
                }
            }
            writer.end_block();
        }
        Stmt::Try {
            body,
            catches,
            finally,
        } => {
            writer.append("try");
            print_block(ctx, writer, body);
            for catch in catches {
                writer.new_line();
                writer.append("catch(");
                writer.append(&catch.var);
                writer.append(":");
                writer.append(&catch.ty);
                writer.append(")");
                print_block(ctx, writer, &catch.body);
            }
            let finally_stmts = finally.as_deref().unwrap_or(&[]);
            if catches.is_empty() || !finally_stmts.is_empty() {
                writer.new_line();
                writer.append("finally");
                print_block(ctx, writer, finally_stmts);
            }
        }
        Stmt::With { target, body } => {
            writer.append("with(");
            print_expr(ctx, writer, target);
            writer.append(")");
            print_block(ctx, writer, body);
        }
        Stmt::Return(value) => {
            if let Some(v) = value {
                writer.append("return ");
                print_expr(ctx, writer, v);
            } else {
                writer.append("return");
            }
        }
        Stmt::Throw(value) => {
            writer.append("throw ");
            print_expr(ctx, writer, value);
        }
        Stmt::Break {
            label,
            script_end_return,
        } => {
            if *script_end_return {
                writer.append("return");
                return;
            }
            writer.append("break");
            if let Some(id) = label {
                writer.append(" loop");
                writer.append_long(*id);
            }
        }
        Stmt::Continue { label } => {
            writer.append("continue");
            if let Some(id) = label {
                writer.append(" loop");
                writer.append_long(*id);
            }
        }
        Stmt::Label(text) => {
            writer.append(text);
            writer.append(":");
        }
        Stmt::Block(stmts) => print_block(ctx, writer, stmts),
        Stmt::Empty => {}
        Stmt::Comment(text) => {
            writer.append(" //");
            writer.append(text);
        }
        Stmt::Text(text, _) => {
            writer.append(text);
        }
        Stmt::Goto { label, body } => {
            if let Some(body) = body {
                if let Some(label) = label {
                    writer.append(label);
                    writer.append(":");
                    writer.new_line();
                }
                print_commands(ctx, writer, body, false);
            } else {
                writer.append("\u{00a7}\u{00a7}goto(");
                writer.append(label.as_deref().unwrap_or(""));
                writer.append(")");
            }
        }
        Stmt::Push { value, as_comment } => {
            if *as_comment {
                if let Some(v) = value {
                    super::print_expr::print_expr_try(ctx, writer, v, "", false);
                }
                return;
            }
            writer.append("\u{00a7}\u{00a7}push(");
            if let Some(v) = value {
                super::print_expr::print_expr_try(ctx, writer, v, "", false);
            }
            writer.append(")");
        }
        Stmt::Pop(resolved) => {
            if let Some(v) = resolved {
                if shape::wraps(v, Prec::Primary, WrapSide::Operand) {
                    writer.append("(");
                    print_expr(ctx, writer, v);
                    writer.append(")");
                } else {
                    print_expr(ctx, writer, v);
                }
            } else {
                writer.append("\u{00a7}\u{00a7}pop()");
            }
        }
    }
}
