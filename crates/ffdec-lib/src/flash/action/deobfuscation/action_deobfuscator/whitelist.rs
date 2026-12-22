// SPDX-License-Identifier: LGPL-3.0-or-later
//! The `executeActions` action whitelist (Java
//! `ActionDeobfuscator.java:1033` instanceof
//! chain; split for the <400-line layout limit).

use crate::flash::action::action::Action;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf4::ActionAdd;
use crate::flash::action::swf4::ActionAnd;
use crate::flash::action::swf4::ActionAsciiToChar;
use crate::flash::action::swf4::ActionCharToAscii;
use crate::flash::action::swf4::ActionDivide;
use crate::flash::action::swf4::ActionEquals;
use crate::flash::action::swf4::ActionGetVariable;
use crate::flash::action::swf4::ActionLess;
use crate::flash::action::swf4::ActionMBAsciiToChar;
use crate::flash::action::swf4::ActionMBStringLength;
use crate::flash::action::swf4::ActionMultiply;
use crate::flash::action::swf4::ActionNot;
use crate::flash::action::swf4::ActionOr;
use crate::flash::action::swf4::ActionSetVariable;
use crate::flash::action::swf4::ActionStringAdd;
use crate::flash::action::swf4::ActionStringEquals;
use crate::flash::action::swf4::ActionStringLength;
use crate::flash::action::swf4::ActionStringLess;
use crate::flash::action::swf4::ActionSubtract;
use crate::flash::action::swf4::ActionToInteger;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::ActionAdd2;
use crate::flash::action::swf5::ActionBitAnd;
use crate::flash::action::swf5::ActionBitLShift;
use crate::flash::action::swf5::ActionBitOr;
use crate::flash::action::swf5::ActionBitRShift;
use crate::flash::action::swf5::ActionBitURShift;
use crate::flash::action::swf5::ActionBitXor;
use crate::flash::action::swf5::ActionDecrement;
use crate::flash::action::swf5::ActionEquals2;
use crate::flash::action::swf5::ActionIncrement;
use crate::flash::action::swf5::ActionInitArray;
use crate::flash::action::swf5::ActionInitObject;
use crate::flash::action::swf5::ActionLess2;
use crate::flash::action::swf5::ActionModulo;
use crate::flash::action::swf5::ActionToNumber;
use crate::flash::action::swf5::ActionToString;
use crate::flash::action::swf5::ActionTypeOf;
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::action::swf5::{ActionCallFunction, ActionDefineLocal, ActionPushDuplicate};
use crate::flash::action::swf6::ActionGreater;
use crate::flash::action::swf6::ActionStringGreater;

/// Java whitelist for `action.execute` dispatch
/// (the big `instanceof` chain at
/// `ActionDeobfuscator.java:1033`).
pub(super) fn is_whitelist_action(action: &dyn Action) -> bool {
    let any = action.as_any();
    any.downcast_ref::<ActionPush>().is_some()
        || any.downcast_ref::<ActionPushDuplicate>().is_some()
        || any.downcast_ref::<ActionAsciiToChar>().is_some()
        || any.downcast_ref::<ActionCharToAscii>().is_some()
        || any.downcast_ref::<ActionDecrement>().is_some()
        || any.downcast_ref::<ActionIncrement>().is_some()
        || any.downcast_ref::<ActionNot>().is_some()
        || any.downcast_ref::<ActionToInteger>().is_some()
        || any.downcast_ref::<ActionToNumber>().is_some()
        || any.downcast_ref::<ActionToString>().is_some()
        || any.downcast_ref::<ActionTypeOf>().is_some()
        || any.downcast_ref::<ActionStringLength>().is_some()
        || any.downcast_ref::<ActionMBAsciiToChar>().is_some()
        || any.downcast_ref::<ActionMBStringLength>().is_some()
        || any.downcast_ref::<ActionAnd>().is_some()
        || any.downcast_ref::<ActionAdd>().is_some()
        || any.downcast_ref::<ActionAdd2>().is_some()
        || any.downcast_ref::<ActionBitAnd>().is_some()
        || any.downcast_ref::<ActionBitLShift>().is_some()
        || any.downcast_ref::<ActionBitOr>().is_some()
        || any.downcast_ref::<ActionBitRShift>().is_some()
        || any.downcast_ref::<ActionBitURShift>().is_some()
        || any.downcast_ref::<ActionBitXor>().is_some()
        || any.downcast_ref::<ActionDivide>().is_some()
        || any.downcast_ref::<ActionEquals>().is_some()
        || any.downcast_ref::<ActionEquals2>().is_some()
        || any.downcast_ref::<ActionGreater>().is_some()
        || any.downcast_ref::<ActionLess>().is_some()
        || any.downcast_ref::<ActionLess2>().is_some()
        || any.downcast_ref::<ActionModulo>().is_some()
        || any.downcast_ref::<ActionMultiply>().is_some()
        || any.downcast_ref::<ActionOr>().is_some()
        || any.downcast_ref::<ActionStringAdd>().is_some()
        || any.downcast_ref::<ActionStringEquals>().is_some()
        || any.downcast_ref::<ActionStringGreater>().is_some()
        || any.downcast_ref::<ActionStringLess>().is_some()
        || any.downcast_ref::<ActionSubtract>().is_some()
        || any.downcast_ref::<ActionIf>().is_some()
        || any.downcast_ref::<ActionJump>().is_some()
        || any.downcast_ref::<ActionDefineLocal>().is_some()
        || any.downcast_ref::<ActionGetVariable>().is_some()
        || any.downcast_ref::<ActionSetVariable>().is_some()
        || any.downcast_ref::<ActionConstantPool>().is_some()
        || any.downcast_ref::<ActionCallFunction>().is_some()
        || any.downcast_ref::<ActionReturn>().is_some()
        || any.downcast_ref::<ActionInitArray>().is_some()
        || any.downcast_ref::<ActionInitObject>().is_some()
        || any.downcast_ref::<ActionEnd>().is_some()
}
