// SPDX-License-Identifier: LGPL-3.0-or-later
//! Genco-as3 tokens for statements.

use genco::quote;
use genco::tokens::static_literal;
use genco_as3::{
    BreakItem, CallItem, CommentItem, ContinueItem, DoWhileItem, ExpressionStatementItem,
    ForInItem, ForItem, ReturnItem, SequenceItem, StandaloneBlockItem, ThrowItem, Tokens,
    WhileItem, WithItem,
};

use super::super::names::PrintCtx;
use super::super::ops::BinOp;
use super::super::shape::{self, WrapSide};
use super::super::{Body, ExprKind, ExprRef, Stmt};
use super::expr::{expr_bool_tokens, expr_tokens, pop_tokens, try_tokens};
use super::group_if;
use super::ops::{assign_local_tokens, assign_tail_tokens};
use super::stmt_flow::{
    cond_list_tokens, expr_list_tokens, if_tokens, labeled, loop_name, switch_tokens,
    try_stmt_tokens,
};

fn stmt_is_empty(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Empty => true,
        Stmt::Decl(tokens) => tokens.is_empty(),
        Stmt::Text(text, _) => text.is_empty(),
        Stmt::Expr(expr) => matches!(expr.kind, ExprKind::Empty),
        _ => false,
    }
}

/// The printable statements of a list, in order.
pub(super) fn commands_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    let items: Vec<Tokens> = stmts
        .iter()
        .filter(|stmt| !stmt_is_empty(stmt))
        .map(|stmt| stmt_tokens(ctx, stmt))
        .collect();
    SequenceItem::tokens(&items)
}

/// Tokens of a whole converted method body.
#[must_use]
pub fn body_tokens(ctx: &PrintCtx, body: &Body) -> Tokens {
    commands_tokens(ctx, &body.stmts)
}

/// A `{ ... }` block of statements.
#[must_use]
pub fn block_tokens(ctx: &PrintCtx, stmts: &[Stmt]) -> Tokens {
    StandaloneBlockItem::tokens(&commands_tokens(ctx, stmts))
}

/// A statement with its terminating `;` where one is needed.
#[must_use]
pub fn stmt_semicoloned_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    stmt_tokens(ctx, stmt)
}

/// Whether the statement ends with a `;` (Java `needsSemicolon`).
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

fn pseudo_call(name: &'static str, args: &[Tokens]) -> Tokens {
    CallItem::tokens(&quote!($(static_literal(name))), args)
}

fn try_value(ctx: &PrintCtx, value: Option<&ExprRef>) -> Option<Tokens> {
    value.map(|v| try_tokens(ctx, v, "", false))
}

fn for_in_tokens(ctx: &PrintCtx, each: bool, expr: &ExprRef, body: &Tokens) -> Tokens {
    let ExprKind::Binary {
        op: BinOp::In,
        left,
        right,
        ..
    } = &expr.kind
    else {
        return quote!(for ($(expr_tokens(ctx, expr))) $(StandaloneBlockItem::tokens(body)));
    };
    let prec = shape::binop_prec(BinOp::In);
    let binding = group_if(
        shape::wraps(left, prec, WrapSide::Left),
        expr_tokens(ctx, left),
    );
    let collection = group_if(
        shape::wraps(right, prec, WrapSide::Right),
        expr_tokens(ctx, right),
    );
    ForInItem::tokens(&binding, &collection, each, body)
}

/// Whether `target = value` just re-assigns a slot to its own
/// displayed name (printed as an empty statement).
fn is_self_slot_assign(ctx: &PrintCtx, stmt: &Stmt) -> bool {
    let Stmt::Assign {
        target,
        value: Some(value),
        compound: None,
        ..
    } = stmt
    else {
        return false;
    };
    let ExprKind::Slot { display, .. } = &target.kind else {
        return false;
    };
    expr_tokens(ctx, value)
        .to_string()
        .is_ok_and(|rendered| rendered == display.as_ref())
}

/// Assignment and temp statements.
fn assign_stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    let tokens = match stmt {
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
            compound_op
                .as_deref()
                .map(|op| (op, compound_value.as_ref())),
            ty.as_ref(),
            *hide_value,
        ),
        Stmt::Assign {
            target,
            value,
            compound,
            ty,
        } => {
            if is_self_slot_assign(ctx, stmt) {
                Tokens::new()
            } else {
                let target_t = expr_tokens(ctx, target);
                let tail_t =
                    assign_tail_tokens(ctx, value.as_ref(), compound.as_deref(), ty.as_ref());
                quote!($target_t$tail_t)
            }
        }
        Stmt::TempDecl { header, value } => {
            let header: &str = header;
            quote!($header$(try_tokens(ctx, value, "", false)))
        }
        Stmt::TempAssign { index, value } => {
            let value_t = value
                .as_ref()
                .map_or_else(Tokens::new, |v| expr_tokens(ctx, v));
            quote!(_temp_$(*index) = $value_t)
        }
        _ => Tokens::new(),
    };
    ExpressionStatementItem::tokens(&tokens)
}

/// Loop statements (with their optional pre-assigned label).
fn loop_stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    match stmt {
        Stmt::While { cond, body, label } => labeled(
            *label,
            WhileItem::tokens(&cond_list_tokens(ctx, cond), &commands_tokens(ctx, body)),
        ),
        Stmt::DoWhile { body, cond, label } => labeled(
            *label,
            DoWhileItem::tokens(&commands_tokens(ctx, body), &cond_list_tokens(ctx, cond)),
        ),
        Stmt::For {
            init,
            cond,
            step,
            body,
            label,
        } => labeled(
            *label,
            ForItem::tokens(
                &expr_list_tokens(ctx, init, ","),
                &expr_bool_tokens(ctx, cond),
                &expr_list_tokens(ctx, step, ","),
                &commands_tokens(ctx, body),
            ),
        ),
        Stmt::ForIn {
            each,
            expr,
            body,
            label,
        } => labeled(
            *label,
            for_in_tokens(ctx, *each, expr, &commands_tokens(ctx, body)),
        ),
        _ => Tokens::new(),
    }
}

/// `goto`/`push`/`pop` statements (pseudo-calls with no AS3 form).
fn stack_stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    match stmt {
        Stmt::Goto { label, body } => match (body, label) {
            (Some(body), Some(label)) => quote!($(&**label):$(commands_tokens(ctx, body))),
            (Some(body), None) => commands_tokens(ctx, body),
            (None, label) => {
                let args: Vec<Tokens> = label.iter().map(|l| quote!($(&**l))).collect();
                ExpressionStatementItem::tokens(&pseudo_call("§§goto", &args))
            }
        },
        Stmt::Push { value, as_comment } => {
            let value_t = try_value(ctx, value.as_ref());
            let tokens = if *as_comment {
                value_t.unwrap_or_default()
            } else {
                pseudo_call("§§push", &value_t.into_iter().collect::<Vec<_>>())
            };
            ExpressionStatementItem::tokens(&tokens)
        }
        Stmt::Pop(resolved) => ExpressionStatementItem::tokens(&pop_tokens(ctx, resolved.as_ref())),
        _ => Tokens::new(),
    }
}

/// Tokens of one statement, including its `;` where needed.
#[must_use]
pub fn stmt_tokens(ctx: &PrintCtx, stmt: &Stmt) -> Tokens {
    match stmt {
        Stmt::Expr(expr) => ExpressionStatementItem::tokens(&expr_tokens(ctx, expr)),
        Stmt::AssignLocal { .. }
        | Stmt::Assign { .. }
        | Stmt::TempDecl { .. }
        | Stmt::TempAssign { .. } => assign_stmt_tokens(ctx, stmt),
        Stmt::If { cond, then_, els } => if_tokens(ctx, cond, then_, els),
        Stmt::While { .. } | Stmt::DoWhile { .. } | Stmt::For { .. } | Stmt::ForIn { .. } => {
            loop_stmt_tokens(ctx, stmt)
        }
        Stmt::Switch {
            scrutinee,
            cases,
            label,
        } => switch_tokens(ctx, scrutinee, cases, *label),
        Stmt::Try { .. } => try_stmt_tokens(ctx, stmt),
        Stmt::With { target, body } => {
            WithItem::tokens(&expr_tokens(ctx, target), &commands_tokens(ctx, body))
        }
        Stmt::Return(value) => {
            ReturnItem::tokens(value.as_ref().map(|v| expr_tokens(ctx, v)).as_ref())
        }
        Stmt::Throw(value) => ThrowItem::tokens(&expr_tokens(ctx, value)),
        Stmt::Break {
            script_end_return: true,
            ..
        } => ReturnItem::tokens(None),
        Stmt::Break { label, .. } => BreakItem::tokens(label.map(loop_name).as_deref()),
        Stmt::Continue { label } => ContinueItem::tokens(label.map(loop_name).as_deref()),
        Stmt::Label(text) => quote!($(&**text):),
        Stmt::Block(stmts) => quote!($(block_tokens(ctx, stmts));),
        Stmt::Decl(tokens) => tokens.clone(),
        Stmt::Empty => Tokens::new(),
        Stmt::Comment(text) => CommentItem::tokens(text),
        Stmt::Text(text, semi) => {
            if *semi {
                quote!($(&**text);)
            } else {
                quote!($(&**text))
            }
        }
        Stmt::Goto { .. } | Stmt::Push { .. } | Stmt::Pop(_) => stack_stmt_tokens(ctx, stmt),
    }
}
