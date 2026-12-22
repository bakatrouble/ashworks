// SPDX-License-Identifier: LGPL-3.0-or-later
//! Typed-catch parsing for `ActionTry.translateContainer`
//! (split from `try_action` for the layout limit).
//! Step-7 flip onto IR statements.

use crate::graph::graph::print_state::is_exit_stmt;
use crate::ir::{ExprKind, ExprRef, Lit, Stmt};

/// Takes one container part (Java `contents.get(i)`;
/// empty when absent, where Java would throw).
pub(super) fn take_part(content: &mut [Vec<Stmt>], index: usize) -> Vec<Stmt> {
    content.get_mut(index).map_or_else(Vec::new, std::mem::take)
}

/// Register number of a cast operand (Java inline
/// DirectValue/RegisterNumber + TemporaryRegister arms).
fn cast_register_number(object: &ExprRef) -> Option<i32> {
    match &object.kind {
        ExprKind::NameExpr { text, .. } => parse_register_name(text),
        ExprKind::GetVariable { name, .. } => match &name.kind {
            ExprKind::Lit(Lit::Str(text)) => parse_register_name(text),
            _ => None,
        },
        ExprKind::Temp { index, .. } => Some(*index),
        ExprKind::Local { reg, .. } => Some(*reg),
        _ => None,
    }
}

/// Parses a `regN` register display name.
fn parse_register_name(text: &str) -> Option<i32> {
    text.strip_prefix("reg")?.parse().ok()
}

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(super) fn parse_catch_typed(
    mut body: Vec<Stmt>,
    catch_register: i32,
    names: &mut Vec<ExprRef>,
    types: &mut Vec<Option<ExprRef>>,
    commands: &mut Vec<Vec<Stmt>>,
) {
    if body.len() < 2 {
        return;
    }
    let mut pos: usize = 0;
    'loopex: while body
        .get(pos)
        .is_some_and(|item| matches!(item, Stmt::TempAssign { .. }))
    {
        let sti_temp = match &body[pos] {
            Stmt::TempAssign { index, .. } => *index,
            _ => -1,
        };
        if pos + 1 >= body.len() {
            break;
        }
        let dup_temp = match &body[pos + 1] {
            Stmt::Push {
                value: Some(value), ..
            } => match &value.kind {
                ExprKind::Temp {
                    index,
                    dup_src: true,
                    ..
                } => Some(*index),
                _ => None,
            },
            _ => None,
        };
        let Some(dup_temp) = dup_temp else {
            break;
        };
        if dup_temp != sti_temp {
            break;
        }
        let Stmt::TempAssign {
            value: Some(value_item),
            ..
        } = &body[pos]
        else {
            break;
        };
        let ExprKind::Convert {
            value: cast_object,
            ty,
        } = &value_item.kind
        else {
            break;
        };
        let Some(reg_number) = cast_register_number(cast_object) else {
            break;
        };
        if reg_number != catch_register {
            break;
        }
        types.push(Some(crate::ir::Expr::new(ExprKind::NameExpr {
            text: ty.name.clone(),
            name: None,
            namespace: None,
        })));
        if pos + 2 >= body.len() {
            break;
        }
        let Stmt::If {
            then_: if_true,
            els: if_false,
            ..
        } = &body[pos + 2]
        else {
            break;
        };
        let on_true = if_true.clone();
        let mut on_false = if_false.clone();
        let mut on_false_pos: usize = 0;
        let on_true_terminal = on_true.last().is_some_and(last_is_terminal_control);
        if if_false.is_empty() && !on_true.is_empty() && on_true_terminal {
            on_false.clone_from(&body);
            on_false_pos = pos + 3;
        }
        if !on_true.is_empty()
            && let Some(name) = define_local_name(&on_true[0])
        {
            names.push(name);
            let mut catch_body = on_true.clone();
            catch_body.remove(0);
            commands.push(catch_body);
            if on_false.len() <= on_false_pos {
                break 'loopex;
            }
            if !matches!(on_false[on_false_pos], Stmt::Pop(..)) {
                break 'loopex;
            }
            pos = on_false_pos + 1;
            body = on_false;
        } else if on_false.len() > on_false_pos
            && let Some(name) = define_local_name(&on_false[on_false_pos])
        {
            names.push(name);
            let mut catch_body = on_false[on_false_pos..].to_vec();
            catch_body.remove(0);
            commands.push(catch_body);
            if !on_true.is_empty() && matches!(on_true[0], Stmt::Pop(..)) {
                pos = 1;
                body = on_true;
            }
        } else {
            break;
        }
    }
    if let Some(name) = body.get(pos).and_then(define_local_name) {
        names.push(name);
        types.push(None);
        let mut catch_body = body.clone();
        if !catch_body.is_empty() {
            catch_body.remove(0);
        }
        if !catch_body.is_empty() {
            catch_body.remove(0);
        }
        commands.push(catch_body);
    }
}

/// The declared name of a define-local statement
/// (Java `DefineLocalActionItem.name`).
fn define_local_name(stmt: &Stmt) -> Option<ExprRef> {
    match stmt {
        Stmt::Expr(expr) => match &expr.kind {
            ExprKind::As2VarDecl { name, .. } => Some(name.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Whether a statement is terminal control (Java
/// ExitItem/BreakItem/ContinueItem last-item check).
fn last_is_terminal_control(stmt: &Stmt) -> bool {
    is_exit_stmt(stmt) || matches!(stmt, Stmt::Break { .. } | Stmt::Continue { .. })
}
