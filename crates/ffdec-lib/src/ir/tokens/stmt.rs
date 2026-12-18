// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 token printing for statements (FLEX-275 S3).

use genco_as3::Tokens;

use super::super::names::PrintCtx;
use super::super::shape::{self, Prec, WrapSide};
use super::super::{Body, ExprKind, Stmt};
use super::expr::{expr_bool_tokens, tokens_inner, try_tokens};
use super::ops::{assign_local_tokens, assign_tail_tokens};
use super::stmt_flow::{
    break_tokens, cond_list_tokens, expr_list_tokens, if_tokens, loop_label_tokens, switch_tokens,
    try_tokens_stmt,
};
use super::wrap_if;

/// Prints a whole body (command-list walk, no braces).
#[must_use]
pub fn body_tokens(ctx: &PrintCtx, body: &Body) -> Tokens {
    commands_tokens(ctx, &body.stmts)
}

/// Prints a braced block.
#[must_use]
pub fn block_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    let mut t = Tokens::new();
    t.append("{");
    for stmt in stmts {
        if stmt_is_empty(stmt) {
            continue;
        }
        t.push();
        t.append(stmt_semicoloned_tokens(ctx, stmt));
    }
    t.push();
    t.append("}");
    t
}

fn commands_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    let mut t = Tokens::new();
    let mut first = true;
    for stmt in stmts {
        if stmt_is_empty(stmt) {
            continue;
        }
        if !first {
            t.push();
        }
        t.append(stmt_semicoloned_tokens(ctx, stmt));
        first = false;
    }
    t
}

pub(super) fn stmt_is_empty(stmt: &Stmt) -> bool {
    matches!(stmt, Stmt::Empty)
        || matches!(stmt, Stmt::Text(text, _) if text.is_empty())
        || matches!(stmt, Stmt::Expr(e) if matches!(e.kind, ExprKind::Empty))
}

/// `toStringSemicoloned` equivalent.
#[must_use]
pub fn stmt_semicoloned_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    if let Stmt::Comment(text) = stmt {
        let mut t = Tokens::new();
        t.append(" //");
        t.append(&**text);
        return t;
    }
    let mut t = stmt_tokens(ctx, stmt);
    if needs_semicolon(stmt) {
        t.append(";");
    }
    t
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
        | Stmt::Empty => false,
        Stmt::Text(_, semi) => *semi,
        Stmt::Goto { body, .. } => body.is_none(),
    }
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single token-printer match over Stmt"
)]
#[must_use]
pub fn stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    match stmt {
        Stmt::Expr(expr) => tokens_inner(ctx, expr),
        Stmt::AssignLocal {
            reg,
            value,
            compound_op,
            compound_value,
            ty,
            hide_value,
        } => assign_local_tokens(
            ctx,
            *reg,
            value.as_ref(),
            compound_op.as_deref(),
            compound_value.as_ref(),
            ty.as_ref(),
            *hide_value,
        ),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
        } => assign_stmt_tokens(
            ctx,
            target,
            value.as_ref(),
            compound.as_deref(),
            ty.as_ref(),
        ),
        Stmt::TempDecl { header, value } => {
            let mut t = Tokens::new();
            t.append(&**header);
            t.append(try_tokens(ctx, value, "", false));
            t
        }
        Stmt::TempAssign { index, value } => {
            let mut t = Tokens::new();
            t.append(format!("_temp_{index} = "));
            if let Some(v) = value {
                t.append(tokens_inner(ctx, v));
            }
            t
        }
        Stmt::If { cond, then_, els } => if_tokens(ctx, cond, then_, els),
        Stmt::While { cond, body, label } => {
            let mut t = loop_label_tokens(*label);
            t.append("while(");
            t.append(cond_list_tokens(ctx, cond));
            t.append(")");
            t.append(block_tokens(ctx, body));
            t
        }
        Stmt::DoWhile { body, cond, label } => {
            let mut t = loop_label_tokens(*label);
            t.append("do");
            t.append(block_tokens(ctx, body));
            t.push();
            t.append("while(");
            t.append(cond_list_tokens(ctx, cond));
            t.append(")");
            t
        }
        Stmt::For {
            init,
            cond,
            step,
            body,
            label,
        } => {
            let mut t = loop_label_tokens(*label);
            t.append("for(");
            t.append(expr_list_tokens(ctx, init, ","));
            t.append("; ");
            t.append(expr_bool_tokens(ctx, cond));
            t.append("; ");
            t.append(expr_list_tokens(ctx, step, ","));
            t.append(")");
            t.append(block_tokens(ctx, body));
            t
        }
        Stmt::ForIn {
            each,
            expr,
            body,
            label,
        } => {
            let mut t = loop_label_tokens(*label);
            t.append(if *each { "for each(" } else { "for(" });
            t.append(tokens_inner(ctx, expr));
            t.append(")");
            t.append(block_tokens(ctx, body));
            t
        }
        Stmt::Switch {
            scrutinee,
            cases,
            label,
        } => switch_tokens(ctx, scrutinee, cases, *label),
        Stmt::Try { .. } => try_tokens_stmt(ctx, stmt).unwrap_or_default(),
        Stmt::With { target, body } => {
            let mut t = Tokens::new();
            t.append("with(");
            t.append(tokens_inner(ctx, target));
            t.append(")");
            t.append(block_tokens(ctx, body));
            t
        }
        Stmt::Return(value) => {
            let mut t = Tokens::new();
            if let Some(v) = value {
                t.append("return ");
                t.append(tokens_inner(ctx, v));
            } else {
                t.append("return");
            }
            t
        }
        Stmt::Throw(value) => {
            let mut t = Tokens::new();
            t.append("throw ");
            t.append(tokens_inner(ctx, value));
            t
        }
        Stmt::Break {
            label,
            script_end_return,
        } => {
            if *script_end_return {
                let mut t = Tokens::new();
                t.append("return");
                return t;
            }
            break_tokens("break", *label)
        }
        Stmt::Continue { label } => break_tokens("continue", *label),
        Stmt::Label(text) => {
            let mut t = Tokens::new();
            t.append(&**text);
            t.append(":");
            t
        }
        Stmt::Block(stmts) => block_tokens(ctx, stmts),
        Stmt::Empty => Tokens::new(),
        Stmt::Comment(text) => {
            let mut t = Tokens::new();
            t.append(" //");
            t.append(&**text);
            t
        }
        Stmt::Text(text, _) => {
            let mut t = Tokens::new();
            t.append(&**text);
            t
        }
        Stmt::Goto { label, body } => {
            let mut t = Tokens::new();
            if let Some(body) = body {
                if let Some(label) = label {
                    t.append(&**label);
                    t.append(":");
                    t.push();
                }
                t.append(commands_tokens(ctx, body));
            } else {
                t.append("\u{00a7}\u{00a7}goto(");
                if let Some(label) = label {
                    t.append(&**label);
                }
                t.append(")");
            }
            t
        }
        Stmt::Push { value, as_comment } => {
            let mut t = Tokens::new();
            if *as_comment {
                if let Some(v) = value {
                    t.append(try_tokens(ctx, v, "", false));
                }
                return t;
            }
            t.append("\u{00a7}\u{00a7}push(");
            if let Some(v) = value {
                t.append(try_tokens(ctx, v, "", false));
            }
            t.append(")");
            t
        }
        Stmt::Pop(resolved) => {
            let mut t = Tokens::new();
            if let Some(v) = resolved {
                t.append(wrap_if(
                    tokens_inner(ctx, v),
                    shape::wraps(v, Prec::Primary, WrapSide::Operand),
                ));
            } else {
                t.append("\u{00a7}\u{00a7}pop()");
            }
            t
        }
    }
}

fn assign_stmt_tokens(
    ctx: &PrintCtx,
    target: &super::super::ExprRef,
    value: Option<&super::super::ExprRef>,
    compound: Option<&str>,
    ty: Option<&super::super::TypeExpr>,
) -> Tokens {
    if compound.is_none()
        && let ExprKind::Slot { display, .. } = &target.kind
        && let Some(v) = value
        && tokens_inner(ctx, v)
            .to_string()
            .is_ok_and(|rendered| rendered == display.as_ref())
    {
        return Tokens::new();
    }
    let mut t = Tokens::new();
    t.append(tokens_inner(ctx, target));
    t.append(assign_tail_tokens(ctx, value, compound, ty));
    t
}
