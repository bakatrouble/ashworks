// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ASMParser.parseAction` dispatch (`ASMParser.java:157-380`):
//! case-insensitive instruction-name routing to the
//! per-action constructors (no-field actions here, field
//! actions in `field_ctors`/`complex_ctors`), the
//! `SwfProfile` hook, and the `Unknown_XX` fallback.
//! Java ends with `a.updateLength()` (`:378`), ported as
//! `update_length(content_bytes_length())` (byte
//! serialization itself is deferred with its slice).

use crate::flash::action::action::Action;
use crate::flash::action::flashlite::ActionFSCommand2;
use crate::flash::action::special::{
    ActionDeobfuscateJump, ActionDeobfuscatePop, ActionEnd, ActionNop,
};
use crate::flash::action::swf1::{
    ActionNextFrame, ActionPlay, ActionPrevFrame, ActionStop, ActionToggleQuality,
};
use crate::flash::action::swf2::ActionStopSounds;
use crate::flash::action::swf4::field::ActionCall;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::simple::{
    ActionAdd, ActionAnd, ActionAsciiToChar, ActionCharToAscii, ActionCloneSprite, ActionDivide,
    ActionEndDrag, ActionEquals, ActionGetProperty, ActionGetTime, ActionGetVariable, ActionLess,
    ActionMBAsciiToChar, ActionMBCharToAscii, ActionMBStringExtract, ActionMBStringLength,
    ActionMultiply, ActionNot, ActionOr, ActionPop, ActionRandomNumber, ActionRemoveSprite,
    ActionSetProperty, ActionSetVariable, ActionStartDrag, ActionStringAdd, ActionStringEquals,
    ActionStringExtract, ActionStringLength, ActionStringLess, ActionSubtract, ActionToInteger,
    ActionTrace,
};
use crate::flash::action::swf5::dynamic::{
    ActionCallFunction, ActionCallMethod, ActionInitArray, ActionInitObject, ActionNewMethod,
    ActionNewObject,
};
use crate::flash::action::swf5::register::ActionReturn;
use crate::flash::action::swf5::{
    ActionAdd2, ActionBitAnd, ActionBitLShift, ActionBitOr, ActionBitRShift, ActionBitURShift,
    ActionBitXor, ActionDecrement, ActionDefineLocal, ActionDefineLocal2, ActionDelete,
    ActionDelete2, ActionEnumerate, ActionEquals2, ActionGetMember, ActionIncrement, ActionLess2,
    ActionModulo, ActionPushDuplicate, ActionSetMember, ActionStackSwap, ActionTargetPath,
    ActionToNumber, ActionToString, ActionTypeOf,
};
use crate::flash::action::swf6::{
    ActionEnumerate2, ActionGreater, ActionInstanceOf, ActionStrictEquals, ActionStringGreater,
};
use crate::flash::action::swf7::{ActionCastOp, ActionExtends, ActionImplementsOp, ActionThrow};

use super::super::action_parse_exception::ActionParseException;
use super::super::flasm_lexer::FlasmLexer;
use super::complex_ctors;
use super::field_ctors;
use super::swf_profile::SwfProfile;
use crate::flash::action::swf4::ActionSetTarget2;

/// Parses one action by instruction name (Java
/// `ASMParser.parseAction`, private static).
pub(super) fn parse_action(
    instruction_name: &str,
    lexer: &mut FlasmLexer,
    constant_pool: &[String],
    version: i32,
    charset: &str,
    profile: Option<&dyn SwfProfile>,
) -> Result<Box<dyn Action>, ActionParseException> {
    // Java compares with compareToIgnoreCase per name.
    let lower = instruction_name.to_lowercase();
    let mut action: Box<dyn Action> = match lower.as_str() {
        "geturl" => field_ctors::from_get_url(lexer, charset)?,
        "gotolabel" => field_ctors::from_go_to_label(lexer, charset)?,
        "gotoframe" => field_ctors::from_goto_frame(lexer, charset)?,
        "nextframe" => Box::new(ActionNextFrame::new()),
        "play" => Box::new(ActionPlay::new()),
        "prevframe" => Box::new(ActionPrevFrame::new()),
        "settarget" => field_ctors::from_set_target(lexer, charset)?,
        "stop" => Box::new(ActionStop::new()),
        "stopsounds" => Box::new(ActionStopSounds::new()),
        "togglequality" => Box::new(ActionToggleQuality::new()),
        "waitforframe" => field_ctors::from_wait_for_frame(lexer, charset, version)?,
        other => parse_action_middle_table(
            instruction_name,
            other,
            lexer,
            constant_pool,
            version,
            charset,
            profile,
        )?,
    };
    // Java a.updateLength() (ASMParser.java:378).
    let content_length = action.content_bytes_length();
    action.action_base_mut().update_length(content_length);
    Ok(action)
}

/// Middle arms of [`parse_action`].
fn parse_action_middle_table(
    instruction_name: &str,
    lower: &str,
    lexer: &mut FlasmLexer,
    constant_pool: &[String],
    version: i32,
    charset: &str,
    profile: Option<&dyn SwfProfile>,
) -> Result<Box<dyn Action>, ActionParseException> {
    let action: Box<dyn Action> = match lower {
        "add" => Box::new(ActionAdd::new()),
        "and" => Box::new(ActionAnd::new()),
        "asciitochar" => Box::new(ActionAsciiToChar::new()),
        "call" => Box::new(ActionCall::new()),
        "chartoascii" => Box::new(ActionCharToAscii::new()),
        "clonesprite" => Box::new(ActionCloneSprite::new()),
        "divide" => Box::new(ActionDivide::new()),
        "enddrag" => Box::new(ActionEndDrag::new()),
        "equals" => Box::new(ActionEquals::new()),
        "getproperty" => Box::new(ActionGetProperty::new()),
        "gettime" => Box::new(ActionGetTime::new()),
        "geturl2" => field_ctors::from_get_url2(lexer, charset)?,
        "getvariable" => Box::new(ActionGetVariable::new()),
        "gotoframe2" => field_ctors::from_goto_frame2(lexer, charset)?,
        "if" => field_ctors::from_if(lexer, charset)?,
        "jump" => field_ctors::from_jump(lexer, charset)?,
        "less" => Box::new(ActionLess::new()),
        "mbasciitochar" => Box::new(ActionMBAsciiToChar::new()),
        "mbchartoascii" => Box::new(ActionMBCharToAscii::new()),
        "mbstringextract" => Box::new(ActionMBStringExtract::new()),
        "mbstringlength" => Box::new(ActionMBStringLength::new()),
        "multiply" => Box::new(ActionMultiply::new()),
        "not" => Box::new(ActionNot::new()),
        "or" => Box::new(ActionOr::new()),
        "pop" => Box::new(ActionPop::new()),
        "push" => complex_ctors::from_push(lexer, constant_pool, charset)?,
        "randomnumber" => Box::new(ActionRandomNumber::new()),
        "removesprite" => Box::new(ActionRemoveSprite::new()),
        "setproperty" => Box::new(ActionSetProperty::new()),
        "settarget2" => Box::new(ActionSetTarget2::new(charset)),
        "setvariable" => Box::new(ActionSetVariable::new()),
        "startdrag" => Box::new(ActionStartDrag::new()),
        "stringadd" => Box::new(ActionStringAdd::new()),
        "stringequals" => Box::new(ActionStringEquals::new()),
        "stringextract" => Box::new(ActionStringExtract::new()),
        "stringlength" => Box::new(ActionStringLength::new()),
        "stringless" => Box::new(ActionStringLess::new()),
        "subtract" => Box::new(ActionSubtract::new()),
        "tointeger" => Box::new(ActionToInteger::new()),
        "trace" => Box::new(ActionTrace::new()),
        "waitforframe2" => field_ctors::from_wait_for_frame2(lexer, charset, version)?,
        other => {
            return parse_action_final_table(
                instruction_name,
                other,
                lexer,
                constant_pool,
                version,
                charset,
                profile,
            );
        }
    };
    Ok(action)
}

/// Tail arms of [`parse_action`].
fn parse_action_final_table(
    instruction_name: &str,
    lower: &str,
    lexer: &mut FlasmLexer,
    constant_pool: &[String],
    version: i32,
    charset: &str,
    profile: Option<&dyn SwfProfile>,
) -> Result<Box<dyn Action>, ActionParseException> {
    let action: Box<dyn Action> = match lower {
        "add2" => Box::new(ActionAdd2::new()),
        "bitand" => Box::new(ActionBitAnd::new()),
        "bitlshift" => Box::new(ActionBitLShift::new()),
        "bitor" => Box::new(ActionBitOr::new()),
        "bitrshift" => Box::new(ActionBitRShift::new()),
        "biturshift" => Box::new(ActionBitURShift::new()),
        "bitxor" => Box::new(ActionBitXor::new()),
        "callfunction" => Box::new(ActionCallFunction::new()),
        "callmethod" => Box::new(ActionCallMethod::new()),
        "constantpool" => complex_ctors::from_constant_pool(lexer, charset)?,
        "decrement" => Box::new(ActionDecrement::new()),
        "definefunction" => complex_ctors::from_define_function(lexer, charset)?,
        "definelocal" => Box::new(ActionDefineLocal::new()),
        "definelocal2" => Box::new(ActionDefineLocal2::new()),
        "delete" => Box::new(ActionDelete::new()),
        "delete2" => Box::new(ActionDelete2::new()),
        "enumerate" => Box::new(ActionEnumerate::new()),
        "equals2" => Box::new(ActionEquals2::new()),
        "getmember" => Box::new(ActionGetMember::new()),
        "increment" => Box::new(ActionIncrement::new()),
        "initarray" => Box::new(ActionInitArray::new()),
        "initobject" => Box::new(ActionInitObject::new()),
        "less2" => Box::new(ActionLess2::new()),
        "modulo" => Box::new(ActionModulo::new()),
        "newmethod" => Box::new(ActionNewMethod::new()),
        "newobject" => Box::new(ActionNewObject::new()),
        "pushduplicate" => Box::new(ActionPushDuplicate::new()),
        "return" => Box::new(ActionReturn::new()),
        "setmember" => Box::new(ActionSetMember::new()),
        "stackswap" => Box::new(ActionStackSwap::new()),
        "storeregister" => field_ctors::from_store_register(lexer, charset)?,
        "targetpath" => Box::new(ActionTargetPath::new()),
        "tonumber" => Box::new(ActionToNumber::new()),
        "tostring" => Box::new(ActionToString::new()),
        "typeof" => Box::new(ActionTypeOf::new()),
        "with" => complex_ctors::from_with(lexer, charset)?,
        "enumerate2" => Box::new(ActionEnumerate2::new()),
        "greater" => Box::new(ActionGreater::new()),
        "instanceof" => Box::new(ActionInstanceOf::new()),
        "strictequals" => Box::new(ActionStrictEquals::new()),
        "stringgreater" => Box::new(ActionStringGreater::new()),
        "castop" => Box::new(ActionCastOp::new()),
        "definefunction2" => field_ctors::from_define_function2(lexer, charset)?,
        "extends" => Box::new(ActionExtends::new(charset)),
        "implementsop" => Box::new(ActionImplementsOp::new(charset)),
        "throw" => Box::new(ActionThrow::new()),
        "try" => complex_ctors::from_try(lexer, version, charset)?,
        "fscommand2" => Box::new(ActionFSCommand2::new(charset)),
        "strictmode" => field_ctors::from_strict_mode(lexer)?,
        "nop" => Box::new(ActionNop::new()),
        "end" => Box::new(ActionEnd::new()),
        "ffdec_deobfuscatepop" => Box::new(ActionDeobfuscatePop::new()),
        "ffdec_deobfuscatejump" => complex_ctors::from_deobfuscate_jump(lexer, charset)?,
        _ => {
            // Java: profile hook first, then Unknown_<hex>.
            if let Some(profile) = profile
                && let Some(profile_action) = profile.parse_action(
                    instruction_name,
                    lexer,
                    constant_pool,
                    version,
                    charset,
                )?
            {
                profile_action
            } else if let Some(action_code) = unknown_code(instruction_name) {
                complex_ctors::from_unknown(action_code, lexer, charset)?
            } else {
                return Err(ActionParseException::new(
                    format!("Unknown instruction name :{instruction_name}"),
                    lexer.yyline(),
                ));
            }
        }
    };
    Ok(action)
}

/// `Unknown_<2 hex digits>` code (Java
/// `ASMParser.java:371-373`): name length 10 (UTF-16 units
/// upstream; chars here), `Unknown_` prefix ignoring case,
/// hex parse of the last two chars. A non-hex suffix
/// throws Java `NumberFormatException` (unchecked); the
/// port returns `None` and the caller falls
/// through to its checked `ActionParseException`.
fn unknown_code(instruction_name: &str) -> Option<i32> {
    let chars: Vec<char> = instruction_name.chars().collect();
    if chars.len() != 10 {
        return None;
    }
    let prefix: String = chars[..8].iter().collect::<String>().to_lowercase();
    if prefix != "unknown_" {
        return None;
    }
    let suffix: String = chars[8..].iter().collect();
    i32::from_str_radix(&suffix, 16).ok()
}

/// Jump/If classification of one parsed action.
#[derive(PartialEq)]
pub(super) enum JumpKind {
    Jump,
    If,
}

/// `(kind, identifier, link address, total length)`.
pub(super) type JumpInfo = (JumpKind, Option<String>, i64, i32);

/// Classifies one parsed action for label resolution.
pub(super) fn parse_jump_kind(action: &dyn Action) -> Option<JumpInfo> {
    if let Some(jump) = action.as_any().downcast_ref::<ActionJump>() {
        return Some((
            JumpKind::Jump,
            jump.identifier.clone(),
            action.get_address(),
            action.get_total_action_length(),
        ));
    }
    if let Some(deobf) = action.as_any().downcast_ref::<ActionDeobfuscateJump>() {
        return Some((
            JumpKind::Jump,
            deobf.jump.identifier.clone(),
            action.get_address(),
            action.get_total_action_length(),
        ));
    }
    action.as_any().downcast_ref::<ActionIf>().map(|if_action| {
        (
            JumpKind::If,
            if_action.identifier.clone(),
            action.get_address(),
            action.get_total_action_length(),
        )
    })
}

/// `setJumpOffset` dispatch of label resolution.
pub(super) fn set_parsed_jump_offset(action: &mut dyn Action, offset: i32) {
    if let Some(jump) = action.as_any_mut().downcast_mut::<ActionJump>() {
        jump.set_jump_offset(offset);
    } else if let Some(deobf) = action.as_any_mut().downcast_mut::<ActionDeobfuscateJump>() {
        deobf.jump.set_jump_offset(offset);
    } else if let Some(if_action) = action.as_any_mut().downcast_mut::<ActionIf>() {
        if_action.set_jump_offset(offset);
    }
}
