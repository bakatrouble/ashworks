// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports (core) of `SWFInputStream.readAction()`
//! (dispatch, covered codes) and
//! `ActionListReader.readActionList` (minimal
//! sequential walk).
//!
//! Documented deviations from the Java reader:
//! - Sequential walk only: no jump queue, container
//!   nesting (define-function/with/try bodies are
//!   skipped by their declared sizes, not nested —
//!   the container slice replaces this), boolean-context reads,
//!   `fixActionList`/`fixConstantPools`/
//!   `updateActionStores` (so `ActionStore.skipped`
//!   stays empty and push constant indexes stay
//!   unresolved), entry `ActionDeobfuscateJump`
//!   insertion (the sequential entry is the first
//!   action), plugin fire, and the mode-1
//!   `ActionDeobfuscator` pass. These land with the
//!   AS1/2 model/graph slices.
//! - All SWF1-SWF7 + flashlite + special codes are
//!   dispatched; every other code reads
//!   as `ActionUnknown`, exactly like Java's default
//!   branch for unhandled codes (profile hook and
//!   `InvalidActionException` handling deferred).
//! - The SWF `version` (Java `sis.swf.version`, used by
//!   wait-for-frame actions) is an explicit parameter
//!   because the ported stream carries no `SWF`.
//! - End-of-stream anywhere inside one action makes
//!   `read_action` return `None` (Java `null`).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::swf_input_stream::SwfInputStream;

use super::action::{Action, UTF8_CHARSET};
use super::action_list::ActionList;
use super::special::{ActionEnd, ActionUnknown};
use super::swf1::{
    ActionGetURL, ActionGotoFrame, ActionNextFrame, ActionPlay, ActionPrevFrame, ActionStop,
    ActionToggleQuality,
};
use super::swf2::ActionStopSounds;
use super::swf3::{ActionGoToLabel, ActionSetTarget, ActionWaitForFrame};
use super::swf4::{
    ActionAdd, ActionAnd, ActionAsciiToChar, ActionCall, ActionCharToAscii, ActionCloneSprite,
    ActionDivide, ActionEndDrag, ActionEquals, ActionGetProperty, ActionGetTime, ActionGetURL2,
    ActionGetVariable, ActionGotoFrame2, ActionIf, ActionJump, ActionLess, ActionMBAsciiToChar,
    ActionMBCharToAscii, ActionMBStringExtract, ActionMBStringLength, ActionMultiply, ActionNot,
    ActionOr, ActionPop, ActionPush, ActionRandomNumber, ActionRemoveSprite, ActionSetProperty,
    ActionSetTarget2, ActionSetVariable, ActionStartDrag, ActionStringAdd, ActionStringEquals,
    ActionStringExtract, ActionStringLength, ActionStringLess, ActionSubtract, ActionToInteger,
    ActionTrace, ActionWaitForFrame2,
};
use super::swf5::field::{ActionConstantPool, ActionDefineFunction, ActionWith};
use super::swf5::register::{ActionReturn, ActionStoreRegister};
use super::swf5::{
    ActionAdd2, ActionBitAnd, ActionBitLShift, ActionBitOr, ActionBitRShift, ActionBitURShift,
    ActionBitXor, ActionCallFunction, ActionCallMethod, ActionDecrement, ActionDefineLocal,
    ActionDefineLocal2, ActionDelete, ActionDelete2, ActionEnumerate, ActionEquals2,
    ActionGetMember, ActionIncrement, ActionInitArray, ActionInitObject, ActionLess2, ActionModulo,
    ActionNewMethod, ActionNewObject, ActionPushDuplicate, ActionSetMember, ActionStackSwap,
    ActionTargetPath, ActionToNumber, ActionToString, ActionTypeOf,
};

use super::flashlite::{ActionFSCommand2, ActionStrictMode};
use super::swf6::{
    ActionEnumerate2, ActionGreater, ActionInstanceOf, ActionStrictEquals, ActionStringGreater,
};
use super::swf7::field::{ActionDefineFunction2, ActionTry};
use super::swf7::{ActionCastOp, ActionExtends, ActionImplementsOp, ActionThrow};

/// SWF6/SWF7/flashlite dispatch (Java `readAction`
/// late cases); `None` when the code is not covered
/// here. The try-length check mirrors Java's
/// `InvalidActionException` conversion (see the arm).
fn read_late_action(
    action_code: i32,
    action_length: i32,
    sis: &mut SwfInputStream<'_>,
    version: i32,
) -> Result<Option<Box<dyn Action>>, EndOfStreamException> {
    let action: Box<dyn Action> = match action_code {
        // SWF6 actions.
        0x54 => Box::new(ActionInstanceOf::new()),
        0x55 => Box::new(ActionEnumerate2::new()),
        0x66 => Box::new(ActionStrictEquals::new()),
        0x67 => Box::new(ActionGreater::new()),
        0x68 => Box::new(ActionStringGreater::new()),
        // SWF7 actions.
        0x8E => Box::new(ActionDefineFunction2::from_stream(sis, action_length)?),
        0x69 => Box::new(ActionExtends::new(UTF8_CHARSET)),
        0x2B => Box::new(ActionCastOp::new()),
        0x2C => Box::new(ActionImplementsOp::new(UTF8_CHARSET)),
        0x8F => {
            // Java ActionTry throws InvalidActionException
            // for actionLength < 7; readAction converts
            // that to a zero-filled ActionUnknown without
            // consuming the payload (the reader's
            // seek-to-next alignment below absorbs it).
            if action_length < 7 {
                Box::new(ActionUnknown::new(0x8F, action_length, UTF8_CHARSET))
            } else {
                Box::new(ActionTry::from_stream(sis, action_length, version)?)
            }
        }
        0x2A => Box::new(ActionThrow::new()),
        // FlashLite actions.
        0x2D => Box::new(ActionFSCommand2::new(UTF8_CHARSET)),
        0x89 => Box::new(ActionStrictMode::from_stream(sis, action_length)?),
        _ => return Ok(None),
    };
    Ok(Some(action))
}

/// SWF5 dispatch (Java `readAction` SWF5 cases);
/// `None` when the code is not a SWF5 code.
fn read_swf5_action(
    action_code: i32,
    action_length: i32,
    sis: &mut SwfInputStream<'_>,
    version: i32,
) -> Result<Option<Box<dyn Action>>, EndOfStreamException> {
    let action: Box<dyn Action> = match action_code {
        // SWF5 field/container actions.
        0x88 => Box::new(ActionConstantPool::from_stream(sis, action_length)),
        0x9B => Box::new(ActionDefineFunction::from_stream(sis, action_length)?),
        0x94 => Box::new(ActionWith::from_stream(sis, action_length, version)?),
        0x87 => Box::new(ActionStoreRegister::from_stream(sis, action_length)?),
        // SWF5 dynamic pop-count actions.
        0x3D => Box::new(ActionCallFunction::new()),
        0x52 => Box::new(ActionCallMethod::new()),
        0x42 => Box::new(ActionInitArray::new()),
        0x43 => Box::new(ActionInitObject::new()),
        0x53 => Box::new(ActionNewMethod::new()),
        0x40 => Box::new(ActionNewObject::new()),
        // SWF5 no-field actions.
        0x3C => Box::new(ActionDefineLocal::new()),
        0x41 => Box::new(ActionDefineLocal2::new()),
        0x3A => Box::new(ActionDelete::new()),
        0x3B => Box::new(ActionDelete2::new()),
        0x46 => Box::new(ActionEnumerate::new()),
        0x49 => Box::new(ActionEquals2::new()),
        0x4E => Box::new(ActionGetMember::new()),
        0x47 => Box::new(ActionAdd2::new()),
        0x48 => Box::new(ActionLess2::new()),
        0x3F => Box::new(ActionModulo::new()),
        0x60 => Box::new(ActionBitAnd::new()),
        0x63 => Box::new(ActionBitLShift::new()),
        0x61 => Box::new(ActionBitOr::new()),
        0x64 => Box::new(ActionBitRShift::new()),
        0x65 => Box::new(ActionBitURShift::new()),
        0x62 => Box::new(ActionBitXor::new()),
        0x51 => Box::new(ActionDecrement::new()),
        0x50 => Box::new(ActionIncrement::new()),
        0x4C => Box::new(ActionPushDuplicate::new()),
        0x3E => Box::new(ActionReturn::new()),
        0x4D => Box::new(ActionStackSwap::new()),
        0x45 => Box::new(ActionTargetPath::new()),
        0x4A => Box::new(ActionToNumber::new()),
        0x4B => Box::new(ActionToString::new()),
        0x44 => Box::new(ActionTypeOf::new()),
        0x4F => Box::new(ActionSetMember::new()),
        _ => return Ok(None),
    };
    Ok(Some(action))
}

fn read_action_inner(
    sis: &mut SwfInputStream<'_>,
    version: i32,
) -> Result<Option<Box<dyn Action>>, EndOfStreamException> {
    let action_code = sis.read_ui8()?;
    if action_code == 0 {
        return Ok(Some(Box::new(ActionEnd::new())));
    }
    let action_length = if action_code >= 0x80 {
        sis.read_ui16()?
    } else {
        0
    };
    if let Some(action) = read_swf5_action(action_code, action_length, sis, version)? {
        return Ok(Some(action));
    }
    if let Some(action) = read_late_action(action_code, action_length, sis, version)? {
        return Ok(Some(action));
    }
    let action: Box<dyn Action> = match action_code {
        // SWF1 actions (flash/action/swf1).
        0x81 => Box::new(ActionGotoFrame::from_stream(sis, action_length)?),
        0x83 => Box::new(ActionGetURL::from_stream(sis, action_length)?),
        0x04 => Box::new(ActionNextFrame::new()),
        0x05 => Box::new(ActionPrevFrame::new()),
        0x06 => Box::new(ActionPlay::new()),
        0x07 => Box::new(ActionStop::new()),
        0x08 => Box::new(ActionToggleQuality::new()),
        // SWF2 actions (flash/action/swf2).
        0x09 => Box::new(ActionStopSounds::new()),
        // SWF3 actions (flash/action/swf3).
        0x8A => Box::new(ActionWaitForFrame::from_stream(
            sis,
            action_length,
            version,
        )?),
        0x8B => Box::new(ActionSetTarget::from_stream(sis, action_length)?),
        0x8C => Box::new(ActionGoToLabel::from_stream(sis, action_length)?),
        // SWF4 field actions.
        0x96 => Box::new(ActionPush::from_stream(sis, action_length)?),
        0x99 => Box::new(ActionJump::from_stream(sis, action_length)?),
        0x9D => Box::new(ActionIf::from_stream(sis, action_length)?),
        0x9E => Box::new(ActionCall::new_with_length(action_length, UTF8_CHARSET)),
        0x9A => Box::new(ActionGetURL2::from_stream(
            sis,
            action_length,
            UTF8_CHARSET,
        )?),
        0x9F => Box::new(ActionGotoFrame2::from_stream(sis, action_length)?),
        0x20 => Box::new(ActionSetTarget2::new(UTF8_CHARSET)),
        0x8D => Box::new(ActionWaitForFrame2::from_stream(
            sis,
            action_length,
            version,
        )?),
        // SWF4 no-field actions.
        0x17 => Box::new(ActionPop::new()),
        0x0A => Box::new(ActionAdd::new()),
        0x0B => Box::new(ActionSubtract::new()),
        0x0C => Box::new(ActionMultiply::new()),
        0x0D => Box::new(ActionDivide::new()),
        0x0E => Box::new(ActionEquals::new()),
        0x0F => Box::new(ActionLess::new()),
        0x10 => Box::new(ActionAnd::new()),
        0x11 => Box::new(ActionOr::new()),
        0x12 => Box::new(ActionNot::new()),
        0x13 => Box::new(ActionStringEquals::new()),
        0x14 => Box::new(ActionStringLength::new()),
        0x21 => Box::new(ActionStringAdd::new()),
        0x15 => Box::new(ActionStringExtract::new()),
        0x29 => Box::new(ActionStringLess::new()),
        0x31 => Box::new(ActionMBStringLength::new()),
        0x35 => Box::new(ActionMBStringExtract::new()),
        0x18 => Box::new(ActionToInteger::new()),
        0x32 => Box::new(ActionCharToAscii::new()),
        0x33 => Box::new(ActionAsciiToChar::new()),
        0x36 => Box::new(ActionMBCharToAscii::new()),
        0x37 => Box::new(ActionMBAsciiToChar::new()),
        0x1C => Box::new(ActionGetVariable::new()),
        0x1D => Box::new(ActionSetVariable::new()),
        0x22 => Box::new(ActionGetProperty::new()),
        0x23 => Box::new(ActionSetProperty::new()),
        0x24 => Box::new(ActionCloneSprite::new()),
        0x25 => Box::new(ActionRemoveSprite::new()),
        0x27 => Box::new(ActionStartDrag::new()),
        0x28 => Box::new(ActionEndDrag::new()),
        0x26 => Box::new(ActionTrace::new()),
        0x34 => Box::new(ActionGetTime::new()),
        0x30 => Box::new(ActionRandomNumber::new()),
        // Java default branch (profile hook deferred).
        _ => Box::new(ActionUnknown::from_stream(
            action_code,
            action_length,
            sis,
            UTF8_CHARSET,
        )?),
    };
    Ok(Some(action))
}

/// Reads one action (Java `SWFInputStream.readAction`);
/// `None` at end of stream (Java `null`). Codes outside
/// the covered SWF1-SWF7/flashlite/special set read as
/// `ActionUnknown` until their slices land.
#[must_use]
pub fn read_action(sis: &mut SwfInputStream<'_>, version: i32) -> Option<Box<dyn Action>> {
    read_action_inner(sis, version).ok().flatten()
}

/// Body size declared by a container header (Java
/// `getContainerSizes` single entry), 0 for ordinary
/// actions. Define-function/with/define-function2/
/// try are covered until the container slice.
fn container_body_size(action: &dyn Action) -> i64 {
    if let Some(define_function) = action.as_any().downcast_ref::<ActionDefineFunction>() {
        i64::from(define_function.code_size)
    } else if let Some(with_action) = action.as_any().downcast_ref::<ActionWith>() {
        i64::from(with_action.code_size)
    } else if let Some(df2) = action.as_any().downcast_ref::<ActionDefineFunction2>() {
        i64::from(df2.code_size)
    } else if let Some(try_action) = action.as_any().downcast_ref::<ActionTry>() {
        try_action.total_body_size()
    } else {
        0
    }
}

/// Reads a sequential action list starting at
/// `start_ip` (Java `ActionListReader.readActionList`
/// core; see the module doc for the deferred passes).
/// An empty read yields an empty list (Java); otherwise
/// a trailing `ActionEnd` is appended when the last
/// action is not already one.
#[must_use]
pub fn read_action_list(
    sis: &mut SwfInputStream<'_>,
    version: i32,
    start_ip: i64,
    end_ip: i64,
) -> ActionList {
    let mut list = ActionList::new(UTF8_CHARSET, version);
    sis.seek(start_ip);
    let mut next_address = start_ip;
    loop {
        let ip = sis.get_pos();
        if end_ip != -1 && ip >= end_ip {
            break;
        }
        let Some(mut action) = read_action(sis, version) else {
            break;
        };
        let total_length = i64::from(action.get_total_action_length());
        action.set_address(ip);
        action.action_base_mut().file_offset = ip;
        // Minimal container handling: skip the body the
        // header declared (nesting lands with the
        // container slice).
        let body_skip = container_body_size(action.as_ref());
        next_address = ip + total_length + body_skip;
        // Java seeks to each action's ip; seeking here
        // keeps the walk aligned even when a read
        // consumed fewer bytes than declared (e.g. the
        // invalid-try ActionUnknown path).
        sis.seek(next_address);
        let is_end = action.action_code() == 0;
        list.actions.push(action);
        if is_end {
            break;
        }
    }
    let needs_end = list
        .actions
        .last()
        .is_some_and(|last| last.action_code() != 0);
    if needs_end {
        let mut end = ActionEnd::new();
        end.set_address(next_address);
        end.action_base_mut().file_offset = next_address;
        list.actions.push(Box::new(end));
    }
    list
}

/// Reads a sequential action list from raw bytes
/// (addresses are 0-based stream offsets).
#[must_use]
pub fn read_action_list_from_bytes(data: &[u8], version: i32) -> ActionList {
    let mut sis = SwfInputStream::new(data);
    read_action_list(&mut sis, version, 0, -1)
}
