// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token emission for statements (FLEX-275 S3).

use genco_as3::Tokens;

use super::super::names::PrintCtx;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{Body, ExprKind, Stmt};
use super::expr::{emit_bool, emit_expr, emit_try};
use super::ops::{emit_assign_local, emit_assign_tail};
use super::sl;
use super::stmt_flow::{
    emit_break, emit_cond_list, emit_expr_list, emit_if, emit_switch, emit_try_stmt,
    emit_while_label,
};

/// Prints a whole body (command-list walk, no braces).
#[must_use]
pub fn body_tokens(ctx: &PrintCtx, body: &Body) -> Tokens {
    let mut out = Tokens::new();
    emit_commands(ctx, &body.stmts, &mut out);
    out
}

pub(super) fn emit_commands(ctx: &PrintCtx, stmts: &[Stmt], out: &mut Tokens) {
    let mut first = true;
    for stmt in stmts {
        if stmt_is_empty(stmt) {
            continue;
        }
        if !first {
            out.push();
        }
        emit_semicoloned(ctx, stmt, out);
        first = false;
    }
}

/// Prints a braced block.
#[must_use]
pub fn block_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    let mut out = Tokens::new();
    emit_block(ctx, stmts, &mut out);
    out
}

pub(super) fn emit_block(ctx: &PrintCtx, stmts: &[Stmt], out: &mut Tokens) {
    sl(out, "{");
    let mut any = false;
    for stmt in stmts {
        if stmt_is_empty(stmt) {
            continue;
        }
        if any {
            out.push();
        } else {
            out.indent();
            any = true;
        }
        emit_semicoloned(ctx, stmt, out);
    }
    if any {
        out.unindent();
    } else {
        out.push();
    }
    sl(out, "}");
}

pub(super) fn stmt_is_empty(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Empty)
        || matches!(stmt, Stmt::Decl(tokens) if tokens.is_empty())
        || matches!(stmt, Stmt::Text(text, _) if text.is_empty())
        || matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::Empty))
}

/// `toStringSemicoloned` equivalent.
#[must_use]
pub fn stmt_semicoloned_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    let mut out = Tokens::new();
    emit_semicoloned(ctx, stmt, &mut out);
    out
}

pub(super) fn emit_semicoloned(ctx: &PrintCtx, stmt: &Stmt, out: &mut Tokens) {
    if let Stmt::Comment(text) = stmt {
        sl(out, " //");
        out.append(text.to_string());
        return;
    }
    emit_stmt(ctx, stmt, out);
    if needs_semicolon(stmt) {
        sl(out, ";");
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
        Stmt::If { .. }
        | Stmt::While { .. }
        | Stmt::For { .. }
        | Stmt::ForIn { .. }
        | Stmt::Switch { .. }
        | Stmt::Try { .. }
        | Stmt::With { .. }
        | Stmt::Label(_)
        | Stmt::Comment(_)
        | Stmt::Decl(_)
        | Stmt::Empty => false,
        Stmt::Text(_, semi) => *semi,
        Stmt::Goto { body, .. } => body.is_none(),
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single token-emitter match over Stmt"
)]
#[must_use]
pub fn stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    let mut out = Tokens::new();
    emit_stmt(ctx, stmt, &mut out);
    out
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single token-emitter match over Stmt"
)]
pub(super) fn emit_stmt(ctx: &PrintCtx, stmt: &Stmt, out: &mut Tokens) {
    match stmt {
        Stmt::Expr(expr) => emit_expr(ctx, expr, out),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => emit_assign_local(
            ctx,
            *reg,
            value.as_ref(),
            compound_op.as_deref(),
            compound_value.as_ref(),
            ty.as_ref(),
            *hide_value,
            out,
        ),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
        } => emit_assign_stmt(
            ctx,
            target,
            value.as_ref(),
            compound.as_deref(),
            ty.as_ref(),
            out,
        ),
        Stmt::TempDecl { header, value } => {
            out.append(header.to_string());
            emit_try(ctx, value, "", false, out);
        }
        Stmt::TempAssign { index, value } => {
            out.append(format!("_temp_{index} = "));
            if let Some(v) = value {
                emit_expr(ctx, v, out);
            }
        }
        Stmt::If { cond, then_, els } => emit_if(ctx, cond, then_, els, out),
        Stmt::While { cond, body, label } => {
            emit_while_label(*label, out);
            sl(out, "while(");
            emit_cond_list(ctx, cond, out);
            sl(out, ")");
            emit_block(ctx, body, out);
        }
        Stmt::DoWhile { body, cond, label } => {
            emit_while_label(*label, out);
            sl(out, "do");
            emit_block(ctx, body, out);
            out.push();
            sl(out, "while(");
            emit_cond_list(ctx, cond, out);
            sl(out, ")");
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            label,
        } => {
            emit_while_label(*label, out);
            sl(out, "for(");
            emit_expr_list(ctx, init, ",", out);
            sl(out, "; ");
            emit_bool(ctx, cond, out);
            sl(out, "; ");
            emit_expr_list(ctx, step, ",", out);
            sl(out, ")");
            emit_block(ctx, body, out);
        }
        Stmt::ForIn {
            each,
            expr,
            body,
            label,
        } => {
            emit_while_label(*label, out);
            sl(out, if *each { "for each(" } else { "for(" });
            emit_expr(ctx, expr, out);
            sl(out, ")");
            emit_block(ctx, body, out);
        }
        Stmt::Switch {
            scrutinee,
            cases,
            label,
        } => emit_switch(ctx, scrutinee, cases, *label, out),
        Stmt::Try { .. } => emit_try_stmt(ctx, stmt, out),
        Stmt::With { target, body } => {
            sl(out, "with(");
            emit_expr(ctx, target, out);
            sl(out, ")");
            emit_block(ctx, body, out);
        }
        Stmt::Return(value) => {
            if let Some(v) = value {
                sl(out, "return ");
                emit_expr(ctx, v, out);
            } else {
                sl(out, "return");
            }
        }
        Stmt::Throw(value) => {
            sl(out, "throw ");
            emit_expr(ctx, value, out);
        }
        Stmt::Break {
            label,
            script_end_return,
        } => {
            if *script_end_return {
                sl(out, "return");
            } else {
                emit_break("break", *label, out);
            }
        }
        Stmt::Continue { label } => emit_break("continue", *label, out),
        Stmt::Label(text) => {
            out.append(text.to_string());
            sl(out, ":");
        }
        Stmt::Block(stmts) => emit_block(ctx, stmts, out),
        Stmt::Decl(tokens) => out.append(tokens),
        Stmt::Empty => {}
        Stmt::Comment(text) => {
            sl(out, " //");
            out.append(text.to_string());
        }
        Stmt::Text(text, _) => out.append(text.to_string()),
        Stmt::Goto { label, body } => {
            if let Some(body) = body {
                if let Some(label) = label {
                    out.append(label.to_string());
                    sl(out, ":");
                    out.push();
                }
                emit_commands(ctx, body, out);
            } else {
                sl(out, "\u{00a7}\u{00a7}goto(");
                if let Some(label) = label {
                    out.append(label.to_string());
                }
                sl(out, ")");
            }
        }
        Stmt::Push { value, as_comment } => {
            if *as_comment {
                if let Some(v) = value {
                    emit_try(ctx, v, "", false, out);
                }
                return;
            }
            sl(out, "\u{00a7}\u{00a7}push(");
            if let Some(v) = value {
                emit_try(ctx, v, "", false, out);
            }
            sl(out, ")");
        }
        Stmt::Pop(resolved) => {
            if let Some(v) = resolved {
                let wrap = shape::wraps(v, Prec::Primary, WrapSide::Operand);
                if wrap {
                    sl(out, "(");
                }
                emit_expr(ctx, v, out);
                if wrap {
                    sl(out, ")");
                }
            } else {
                sl(out, "\u{00a7}\u{00a7}pop()");
            }
        }
    }
}

fn emit_assign_stmt(
    ctx: &PrintCtx,
    target: &super::super::ExprRef,
    value: Option<&super::super::ExprRef>,
    compound: Option<&str>,
    ty: Option<&super::super::TypeExpr>,
    out: &mut Tokens,
) {
    if compound.is_none()
        && let ExprKind::Slot { display, .. } = &target.kind
        && let Some(v) = value
    {
        let mut scratch = Tokens::new();
        emit_expr(ctx, v, &mut scratch);
        if scratch
            .to_string()
            .is_ok_and(|rendered| rendered == display.as_ref())
        {
            return;
        }
    }
    emit_expr(ctx, target, out);
    emit_assign_tail(ctx, value, compound, ty, out);
}
