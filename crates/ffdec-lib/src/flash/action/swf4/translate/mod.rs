// SPDX-License-Identifier: LGPL-3.0-or-later
//! `translate` wiring for SWF4 actions (Java
//! per-subclass long `translate` overloads, ported onto
//! the short `Action::action_translate` hook).
//!
//! Documented deviations:
//! - `ActionJump`/`ActionIf` (graph-part branching) and
//!   `ActionWaitForFrame2` (`ActionGraph.translateViaGraph`)
//!   stay deferred with the ActionGraph slice.
//! - Log lines for invalid property indexes are dropped
//!   (index falls back to 0, as upstream defaults).
//! - Identity (`==`) branches in variable/property
//!   assignment detection (Eval/Duplicate chains) are
//!   skipped: the port clones items, so Java identity
//!   cannot hold (documented clone limitation).

pub mod property;
pub mod push;
pub mod simple;
pub mod url2;
pub mod vars;

use crate::flash::action::action::Action;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::item_arena::ItemId;
use crate::graph::model::pop_item::PopItem;
use crate::graph::translate_stack::TranslateStack;

/// Translation shape of a no-field SWF4 action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimpleKind {
    /// Binary op with `version2 = false` argument
    /// (Add/Eq/Lt shapes).
    BinaryVersion2,
    /// Plain binary op.
    BinaryPlain,
    /// Unary op over one operand.
    Unary,
    /// Not (invert).
    Not,
    /// String/social extract (value, index, count).
    Extract3,
    /// GetTime push.
    GetTime,
    /// Pop with literal elision.
    Pop,
    /// Output one popped operand (trace/remove).
    Output1,
    /// Output a constructed item with no pops
    /// (EndDrag).
    Output0,
    /// CloneSprite three-operand output.
    CloneSprite,
    /// StartDrag pops.
    StartDrag,
    /// Get property.
    GetProperty,
    /// Set property.
    SetProperty,
    /// Get variable.
    GetVariable,
    /// Set variable.
    SetVariable,
}

/// Source instruction for built items (Java `this`).
#[must_use]
pub fn src_of(action: &dyn Action) -> Option<crate::graph::item_arena::SourceId> {
    Some(action.clone_rc())
}

/// Line-start instruction (Java `lineStartAction`).
#[must_use]
pub fn line_of(local_data: &dyn BaseLocalData) -> Option<crate::graph::item_arena::SourceId> {
    local_data.line_start_instruction()
}

/// Pops an operand (Java `stack.pop()`; empty stacks
/// yield the fallback pop item, as Java's
/// `TranslateStack` does when a path is set).
#[must_use]
pub fn pop_required(stack: &mut TranslateStack) -> crate::graph::item_arena::ItemId {
    stack.pop().unwrap_or_else(|| {
        crate::graph::item_arena::alloc_current(Box::new(PopItem::fresh_for_stack()))
    })
}

/// Dispatches a no-field SWF4 action translation.
#[expect(
    clippy::expect_used,
    reason = "unit arena installed by translate entry points"
)]
pub fn translate_simple(
    kind: SimpleKind,
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src = src_of(action);
    let line = line_of(local_data);
    match kind {
        SimpleKind::BinaryVersion2 => simple::binary_version2(src, line, action, stack),
        SimpleKind::BinaryPlain => simple::binary_plain(&src, &line, action, stack),
        SimpleKind::Unary => simple::unary(&src, &line, action, stack),
        SimpleKind::Not => {
            let operand = pop_required(stack);
            stack.push(
                crate::graph::item_arena::with_item(operand, |item| item.invert(src, operand))
                    .expect("unit arena installed"),
            );
        }
        SimpleKind::Extract3 => simple::extract3(src, line, action, stack),
        SimpleKind::GetTime => {
            stack.push(crate::graph::item_arena::alloc_current(Box::new(
                crate::flash::action::model::GetTimeActionItem::new(src, line),
            )));
        }
        SimpleKind::Pop => simple::pop(stack, output),
        SimpleKind::Output1 => simple::output1(src, line, action, stack, output),
        SimpleKind::Output0 => simple::output0(src, line, action, stack),
        SimpleKind::CloneSprite => simple::clone_sprite(src, line, stack, output),
        SimpleKind::StartDrag => simple::start_drag(src, line, stack, output),
        SimpleKind::GetProperty => property::translate_get_property(src, line, stack),
        SimpleKind::SetProperty => {
            property::translate_set_property(src, line, local_data, stack, output);
        }
        SimpleKind::GetVariable => vars::translate_get_variable(src, line, local_data, stack),
        SimpleKind::SetVariable => {
            vars::translate_set_variable(src, line, local_data, stack, output);
        }
    }
}
