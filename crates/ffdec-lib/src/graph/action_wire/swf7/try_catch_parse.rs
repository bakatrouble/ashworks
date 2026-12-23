// SPDX-License-Identifier: LGPL-3.0-or-later
//! Typed-catch parsing for `ActionTry.translateContainer`
//! (split from `try_action` for the layout limit).
//! Step-7 flip onto IR statements.

use crate::graph::print::print_state::is_exit_stmt;
use crate::ir::{ExprKind, ExprRef, Lit, Stmt};

/// Takes one container part (Java `contents.get(i)`;
/// empty when absent, where Java would throw).
pub(super) fn take_container_segment(content: &mut [Vec<Stmt>], index: usize) -> Vec<Stmt> {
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

/// Branch handling of [`parse_catch_typed`]: consumes
/// the true/false statement lists for one typed catch.
struct CatchBranchesInputs<'a> {
    on_true: Vec<Stmt>,
    on_false: Vec<Stmt>,
    on_false_pos: usize,
    names: &'a mut Vec<ExprRef>,
    commands: &'a mut Vec<Vec<Stmt>>,
}

/// Outcome of [`handle_catch_branches`].
enum CatchOutcome {
    /// Continue the loop with this body/position.
    Restart(Vec<Stmt>, usize),
    /// Continue the loop unchanged.
    Keep,
    /// Break out of the loop.
    Break,
}

fn handle_catch_branches(args: CatchBranchesInputs<'_>) -> CatchOutcome {
    let CatchBranchesInputs {
        on_true,
        on_false,
        on_false_pos,
        names,
        commands,
    } = args;
    if !on_true.is_empty()
        && let Some(name) = define_local_name(&on_true[0])
    {
        names.push(name);
        let mut catch_body = on_true.clone();
        catch_body.remove(0);
        commands.push(catch_body);
        if on_false.len() <= on_false_pos {
            return CatchOutcome::Break;
        }
        if !matches!(on_false[on_false_pos], Stmt::Pop(..)) {
            return CatchOutcome::Break;
        }
        return CatchOutcome::Restart(on_false, on_false_pos + 1);
    }
    if on_false.len() > on_false_pos
        && let Some(name) = define_local_name(&on_false[on_false_pos])
    {
        names.push(name);
        let mut catch_body = on_false[on_false_pos..].to_vec();
        catch_body.remove(0);
        commands.push(catch_body);
        if !on_true.is_empty() && matches!(on_true[0], Stmt::Pop(..)) {
            return CatchOutcome::Restart(on_true, 1);
        }
        return CatchOutcome::Keep;
    }
    CatchOutcome::Break
}

/// Header-match phase of [`parse_catch_typed`]: matches
/// the temp/dup/cast-register pattern at `pos` and
/// records the catch type; `false` ends the loop.
fn match_catch_header(
    body: &[Stmt],
    pos: usize,
    catch_register: i32,
    types: &mut Vec<Option<ExprRef>>,
) -> bool {
    let sti_temp = match &body[pos] {
        Stmt::TempAssign { index, .. } => *index,
        _ => -1,
    };
    if pos + 1 >= body.len() {
        return false;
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
        return false;
    };
    if dup_temp != sti_temp {
        return false;
    }
    let Stmt::TempAssign {
        value: Some(value_item),
        ..
    } = &body[pos]
    else {
        return false;
    };
    let ExprKind::Convert {
        value: cast_object,
        ty,
    } = &value_item.kind
    else {
        return false;
    };
    let Some(reg_number) = cast_register_number(cast_object) else {
        return false;
    };
    if reg_number != catch_register {
        return false;
    }
    types.push(Some(crate::ir::Expr::new(ExprKind::NameExpr {
        text: ty.name.clone(),
        name: None,
        namespace: None,
    })));
    true
}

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
        if !match_catch_header(&body, pos, catch_register, types) {
            break;
        }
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
        match handle_catch_branches(CatchBranchesInputs {
            on_true,
            on_false,
            on_false_pos,
            names,
            commands,
        }) {
            CatchOutcome::Restart(new_body, new_pos) => {
                body = new_body;
                pos = new_pos;
            }
            CatchOutcome::Keep => {}
            CatchOutcome::Break => break 'loopex,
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
