// SPDX-License-Identifier: LGPL-3.0-or-later
//! `translate` wiring for SWF5/SWF6/SWF7/flashlite
//! actions (Java per-subclass long `translate`
//! overloads ported onto the short hook).
//!
//! Documented deviations:
//! - `ActionDefineFunction`, `ActionDefineFunction2`,
//!   `ActionWith`, `ActionTry` (container translates
//!   via `ActionGraph`) and `ActionConstantPool`
//!   (pool installation is the reader's job) stay
//!   deferred with the ActionGraph/reader slices.
//! - `popInitializerArgument`'s `TranslateException`
//!   becomes a panic with the same message (port
//!   translate hooks are infallible).
//! - Identity (`==`) branches in set-member detection
//!   are skipped (clone limitation, as in SWF4).

pub mod calls;
pub mod register;
pub mod simple;
pub mod vars;
pub mod vars_inner;

use crate::flash::action::action::Action;
use crate::flash::action::swf4::translate::pop_required;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::translate_stack::TranslateStack;

pub use crate::flash::action::swf4::translate::{line_of, src_of};

/// Maximum argument count expanded on missing operands
/// (Java `MAX_UNKNOWN_ARGUMENTS`).
pub const MAX_UNKNOWN_ARGUMENTS: i64 = 65536;

/// Java `Action.popLong`: pop (through duplicates) and
/// read as long (0 for non-direct items).
#[must_use]
pub fn pop_long(stack: &mut TranslateStack) -> i64 {
    let item_box = pop_required(stack);
    let item_id = crate::graph::item_arena::alloc_current(item_box);
    let item =
        crate::graph::item_arena::with_item(item_id, |item| item.get_through_duplicate(item_id))
            .unwrap_or(item_id);
    if crate::graph::unit_arena::must_rc(item).as_any().downcast_ref::<crate::flash::action::model::direct_value_action_item::DirectValueActionItem>().is_some() {
        return crate::graph::item_arena::with_item(item, |item| item.get_as_long()).unwrap_or_default();
    }
    0
}

/// Java `Action.popInitializerArgument`.
#[must_use]
pub fn pop_initializer_argument(
    stack: &mut TranslateStack,
    argument_count: i64,
    action_name: &str,
) -> Box<dyn GraphTargetItem> {
    let empty_pops = stack.empty_pop_count;
    let result = pop_required(stack);
    assert!(
        argument_count <= MAX_UNKNOWN_ARGUMENTS || stack.empty_pop_count == empty_pops,
        "Missing stack operands for {action_name} with {argument_count} arguments"
    );
    result
}

/// Translation shape of a no-field SWF5+ action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Binary op with `version2 = true` (Add2/Eq2/Lt2).
    BinaryVersion2,
    /// Plain binary op.
    BinaryPlain,
    /// Unary op (Increment/Decrement/conversions).
    Unary,
    /// GetMember.
    GetMember,
    /// Delete with object.
    Delete,
    /// Delete without object.
    Delete2,
    /// Enumerate (pushes EnumeratedValue, wraps object).
    Enumerate,
    /// Enumerate2 (SWF6).
    Enumerate2,
    /// CastOp (SWF7).
    CastOp,
    /// Extends output (SWF7).
    Extends,
    /// Throw output (SWF7).
    Throw,
    /// DefineLocal.
    DefineLocal,
    /// DefineLocal2.
    DefineLocal2,
    /// SetMember.
    SetMember,
    /// PushDuplicate.
    PushDuplicate,
    /// StackSwap.
    StackSwap,
}

/// Dispatches a no-field SWF5+ translation.
pub fn translate_simple(
    kind: Kind,
    action: &dyn Action,
    local_data: &mut dyn BaseLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ItemId>,
) {
    let src = src_of(action);
    let line = line_of(local_data);
    match kind {
        Kind::BinaryVersion2 => simple::binary_version2(src, line, action, stack),
        Kind::BinaryPlain => simple::binary_plain(&src, &line, action, stack),
        Kind::Unary => simple::unary(&src, &line, action, stack),
        Kind::GetMember => simple::get_member(src, line, stack),
        Kind::Delete => simple::delete(src, line, stack),
        Kind::Delete2 => simple::delete2(src, line, stack),
        Kind::Enumerate => simple::enumerate(src, line, stack, output),
        Kind::Enumerate2 => simple::enumerate2(src, line, stack, output),
        Kind::CastOp => simple::cast_op(src, line, stack),
        Kind::Extends => simple::extends(src, line, stack, output),
        Kind::Throw => simple::throw(src, line, stack, output),
        Kind::DefineLocal => vars::define_local(src, line, local_data, stack, output),
        Kind::DefineLocal2 => vars::define_local2(src, line, stack, output),
        Kind::SetMember => vars::set_member(&src, &line, local_data, stack, output),
        Kind::PushDuplicate => register::push_duplicate(action, local_data, stack, output),
        Kind::StackSwap => register::stack_swap(action, local_data, stack, output),
    }
}
