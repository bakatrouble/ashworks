// SPDX-License-Identifier: LGPL-3.0-or-later
//! The `executeActions` action whitelist (Java
//! `ActionDeobfuscator.java:1033` instanceof
//! chain; split for the <400-line layout limit).

use crate::flash::action::action::Action;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::ActionSetVariable;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::action::swf5::{ActionCallFunction, ActionDefineLocal, ActionPushDuplicate};

/// Java whitelist for `action.execute` dispatch
/// (the big `instanceof` chain at
/// `ActionDeobfuscator.java:1033`).
#[expect(
    clippy::too_many_lines,
    reason = "Java instanceof whitelist chain ported as written"
)]
pub(super) fn is_whitelist_action(action: &dyn Action) -> bool {
    let any = action.as_any();
    any.downcast_ref::<ActionPush>().is_some()
        || any.downcast_ref::<ActionPushDuplicate>().is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionAsciiToChar>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionCharToAscii>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionDecrement>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionIncrement>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionNot>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionToInteger>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionToNumber>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionToString>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionTypeOf>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionStringLength>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionMBAsciiToChar>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionMBStringLength>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionAnd>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionAdd>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionAdd2>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionBitAnd>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionBitLShift>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionBitOr>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionBitRShift>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionBitURShift>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionBitXor>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionDivide>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionEquals>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionEquals2>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf6::ActionGreater>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionLess>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionLess2>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionModulo>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionMultiply>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionOr>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionStringAdd>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionStringEquals>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf6::ActionStringGreater>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionStringLess>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionSubtract>()
            .is_some()
        || any.downcast_ref::<ActionIf>().is_some()
        || any.downcast_ref::<ActionJump>().is_some()
        || any.downcast_ref::<ActionDefineLocal>().is_some()
        || any
            .downcast_ref::<crate::flash::action::swf4::ActionGetVariable>()
            .is_some()
        || any.downcast_ref::<ActionSetVariable>().is_some()
        || any.downcast_ref::<ActionConstantPool>().is_some()
        || any.downcast_ref::<ActionCallFunction>().is_some()
        || any.downcast_ref::<ActionReturn>().is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionInitArray>()
            .is_some()
        || any
            .downcast_ref::<crate::flash::action::swf5::ActionInitObject>()
            .is_some()
        || any.downcast_ref::<ActionEnd>().is_some()
}
