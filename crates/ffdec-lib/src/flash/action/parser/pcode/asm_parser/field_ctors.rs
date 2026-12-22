// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-action FlasmLexer constructors for `ASMParser`:
//! ports of the `(FlasmLexer, ...)` constructors on the
//! AS1/2 action classes, plus the `Action` lex helpers
//! they share (`Action.java:319-401`).
//!
//! These bodies live in the pcode package in this port
//! (the sibling action-model files carry the plain and
//! stream constructors); each function cites its Java
//! constructor. Java `updateLength()` at the end of
//! `ASMParser.parseAction` is applied by the dispatcher.

use crate::flash::action::action::{Action, ActionBase};
use crate::flash::action::flashlite::ActionStrictMode;
use crate::flash::action::swf1::{ActionGetURL, ActionGotoFrame};
use crate::flash::action::swf3::{ActionGoToLabel, ActionSetTarget, ActionWaitForFrame};
use crate::flash::action::swf4::field::ActionGotoFrame2;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::url::ActionGetURL2;
use crate::flash::action::swf4::wait::ActionWaitForFrame2;
use crate::flash::action::swf5::register::ActionStoreRegister;
use crate::flash::action::swf7::field::{ActionDefineFunction2, DefineFunction2Flags};

use super::super::action_parse_exception::ActionParseException;
use super::super::asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};
use super::super::flasm_lexer::FlasmLexer;

/// `lexString` (Java `Action.java:319-325`).
pub(super) fn lex_string(lexer: &mut FlasmLexer) -> Result<String, ActionParseException> {
    let symb = lexer.lex()?;
    if symb.typ != ASMParsedSymbol::TYPE_STRING {
        return Err(ActionParseException::new("String expected", lexer.yyline()));
    }
    Ok(symb.as_str().unwrap_or_default().to_string())
}

/// `lexBlockOpen` (Java `Action.java:334-339`; message
/// preserved verbatim incl. the trailing space).
pub(super) fn lex_block_open(lexer: &mut FlasmLexer) -> Result<(), ActionParseException> {
    let symb = lexer.lex()?;
    if symb.typ != ASMParsedSymbol::TYPE_BLOCK_START {
        return Err(ActionParseException::new(
            "Block startServer ",
            lexer.yyline(),
        ));
    }
    Ok(())
}

/// `lexIdentifier` (Java `Action.java:349-355`).
pub(super) fn lex_identifier(lexer: &mut FlasmLexer) -> Result<String, ActionParseException> {
    let symb = lexer.lex()?;
    if symb.typ != ASMParsedSymbol::TYPE_IDENTIFIER {
        return Err(ActionParseException::new(
            "Identifier expected",
            lexer.yyline(),
        ));
    }
    Ok(symb.as_str().unwrap_or_default().to_string())
}

/// `lexLong` (Java `Action.java:365-371`).
pub(super) fn lex_long(lexer: &mut FlasmLexer) -> Result<i64, ActionParseException> {
    let symb = lexer.lex()?;
    if symb.typ != ASMParsedSymbol::TYPE_INTEGER {
        return Err(ActionParseException::new(
            "Integer expected",
            lexer.yyline(),
        ));
    }
    Ok(symb.as_integer().unwrap_or_default())
}

/// `lexBoolean` (Java `Action.java:381-387`).
pub(super) fn lex_boolean(lexer: &mut FlasmLexer) -> Result<bool, ActionParseException> {
    let symb = lexer.lex()?;
    if symb.typ != ASMParsedSymbol::TYPE_BOOLEAN {
        return Err(ActionParseException::new(
            "Boolean expected",
            lexer.yyline(),
        ));
    }
    Ok(matches!(symb.value, AsmSymbolValue::Bool(true)))
}

/// `lexOptionalComma` (Java `Action.java:396-401`).
pub(super) fn lex_optional_comma(lexer: &mut FlasmLexer) -> Result<(), ActionParseException> {
    let symb = lexer.lex()?;
    if symb.typ != ASMParsedSymbol::TYPE_COMMA {
        lexer.pushback(symb);
    }
    Ok(())
}

/// `ActionGetURL(FlasmLexer, charset)`
/// (`ActionGetURL.java:103-108`).
pub(super) fn from_get_url(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let url_string = lex_string(lexer)?;
    lex_optional_comma(lexer)?;
    let target_string = lex_string(lexer)?;
    Ok(Box::new(ActionGetURL::new(
        &url_string,
        &target_string,
        charset,
    )))
}

/// `ActionGotoFrame(FlasmLexer, charset)`
/// (`ActionGotoFrame.java:107-110`; Java `(int)` cast).
pub(super) fn from_goto_frame(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionGotoFrame frame number; out-of-range asm lexemes wrap"
    )]
    let frame = lex_long(lexer)? as i32;
    Ok(Box::new(ActionGotoFrame::new(frame, charset)))
}

/// `ActionGoToLabel(FlasmLexer, charset)`
/// (`ActionGoToLabel.java:110-113`).
pub(super) fn from_go_to_label(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let label = lex_string(lexer)?;
    Ok(Box::new(ActionGoToLabel::new(&label, charset)))
}

/// `ActionSetTarget(FlasmLexer, charset)`
/// (`ActionSetTarget.java:117-120`).
pub(super) fn from_set_target(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let target_name = lex_string(lexer)?;
    Ok(Box::new(ActionSetTarget::new(&target_name, charset)))
}

/// `ActionWaitForFrame(FlasmLexer, charset, swfVersion)`
/// (`ActionWaitForFrame.java:130-137`; `super(0x8A, -1,
/// charset)` preserved in the base state).
pub(super) fn from_wait_for_frame(
    lexer: &mut FlasmLexer,
    charset: &str,
    version: i32,
) -> Result<Box<dyn Action>, ActionParseException> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionWaitForFrame frame number; out-of-range asm lexemes wrap"
    )]
    let frame = lex_long(lexer)? as i32;
    lex_optional_comma(lexer)?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionWaitForFrame skip count; out-of-range asm lexemes wrap"
    )]
    let skip_count = lex_long(lexer)? as i32;
    Ok(Box::new(ActionWaitForFrame {
        base: ActionBase::new(0x8A, -1, charset),
        frame,
        skip_count,
        skipped: Vec::new(),
        swf_version: version,
    }))
}

/// `ActionGetURL2(FlasmLexer, charset)`
/// (`ActionGetURL2.java:156-174`): a leading boolean means
/// the old `sendVarsMethod`-last layout (19.1.0–20.0.0).
pub(super) fn from_get_url2(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let symb = lexer.lex()?;
    let send_vars_method_last = symb.typ == ASMParsedSymbol::TYPE_BOOLEAN;
    lexer.pushback(symb);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionGetURL2 sendVarsMethod in leading position; out-of-range asm lexemes wrap"
    )]
    let mut send_vars_method = if send_vars_method_last {
        0
    } else {
        lex_long(lexer)? as i32
    };
    if !send_vars_method_last {
        lex_optional_comma(lexer)?;
    }
    let load_variables_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let load_target_flag = lex_boolean(lexer)?;
    if send_vars_method_last {
        lex_optional_comma(lexer)?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "wrapping narrowing of the lexed long to the ActionGetURL2 sendVarsMethod in trailing position; out-of-range asm lexemes wrap"
        )]
        {
            send_vars_method = lex_long(lexer)? as i32;
        }
    }
    Ok(Box::new(ActionGetURL2::new(
        send_vars_method,
        load_variables_flag,
        load_target_flag,
        charset,
    )))
}

/// `ActionGotoFrame2(FlasmLexer, charset)`
/// (`ActionGotoFrame2.java:138-147`).
pub(super) fn from_goto_frame2(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let scene_bias_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let play_flag = lex_boolean(lexer)?;
    let mut scene_bias = 0;
    if scene_bias_flag {
        lex_optional_comma(lexer)?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "wrapping narrowing of the lexed long to the ActionGotoFrame2 scene bias; out-of-range asm lexemes wrap"
        )]
        {
            scene_bias = lex_long(lexer)? as i32;
        }
    }
    Ok(Box::new(ActionGotoFrame2::new(
        play_flag,
        scene_bias_flag,
        scene_bias,
        charset,
    )))
}

/// `ActionIf(FlasmLexer, charset)` (`ActionIf.java:151-154`).
pub(super) fn from_if(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let identifier = lex_identifier(lexer)?;
    let mut action = ActionIf::new(0, charset);
    action.identifier = Some(identifier);
    Ok(Box::new(action))
}

/// `ActionJump(FlasmLexer, charset)` (`ActionJump.java:150-153`).
pub(super) fn from_jump(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let identifier = lex_identifier(lexer)?;
    let mut action = ActionJump::new(0, charset);
    action.identifier = Some(identifier);
    Ok(Box::new(action))
}

/// `ActionWaitForFrame2(FlasmLexer, charset, swfVersion)`
/// (`ActionWaitForFrame2.java:146-151`).
pub(super) fn from_wait_for_frame2(
    lexer: &mut FlasmLexer,
    charset: &str,
    version: i32,
) -> Result<Box<dyn Action>, ActionParseException> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionWaitForFrame2 skip count; out-of-range asm lexemes wrap"
    )]
    let skip_count = lex_long(lexer)? as i32;
    Ok(Box::new(ActionWaitForFrame2::new(
        skip_count, charset, version,
    )))
}

/// `ActionStoreRegister(FlasmLexer, charset)`
/// (`ActionStoreRegister.java:109-112`).
pub(super) fn from_store_register(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionStoreRegister register number; out-of-range asm lexemes wrap"
    )]
    let register_number = lex_long(lexer)? as i32;
    Ok(Box::new(ActionStoreRegister::new(register_number, charset)))
}

/// `ActionStrictMode(FlasmLexer, charset)`
/// (`ActionStrictMode.java:77-80`; the ported plain ctor
/// carries the UTF-8 charset stand-in).
pub(super) fn from_strict_mode(
    lexer: &mut FlasmLexer,
) -> Result<Box<dyn Action>, ActionParseException> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionStrictMode mode; out-of-range asm lexemes wrap"
    )]
    let mode = lex_long(lexer)? as i32;
    Ok(Box::new(ActionStrictMode::new(mode)))
}

/// `ActionDefineFunction2(FlasmLexer, charset)`
/// (`ActionDefineFunction2.java:230-262`); `codeSize`
/// stays 0 until `parseDivision`.
pub(super) fn from_define_function2(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let function_name = lex_string(lexer)?;
    lex_optional_comma(lexer)?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionDefineFunction2 parameter count; out-of-range asm lexemes wrap"
    )]
    let num_params = lex_long(lexer)? as i32;
    lex_optional_comma(lexer)?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "wrapping narrowing of the lexed long to the ActionDefineFunction2 register count; out-of-range asm lexemes wrap"
    )]
    let register_count = lex_long(lexer)? as i32;
    lex_optional_comma(lexer)?;
    let preload_parent_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let preload_root_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let suppress_super_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let preload_super_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let suppress_arguments_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let preload_arguments_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let suppress_this_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let preload_this_flag = lex_boolean(lexer)?;
    lex_optional_comma(lexer)?;
    let preload_global_flag = lex_boolean(lexer)?;
    let mut param_registers = Vec::new();
    let mut param_names = Vec::new();
    for _ in 0..num_params {
        lex_optional_comma(lexer)?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "wrapping narrowing of the lexed long to each ActionDefineFunction2 parameter register; out-of-range asm lexemes wrap"
        )]
        let register = lex_long(lexer)? as i32;
        param_registers.push(register);
        lex_optional_comma(lexer)?;
        param_names.push(lex_string(lexer)?);
    }
    lex_block_open(lexer)?;
    Ok(Box::new(ActionDefineFunction2::new(
        &function_name,
        DefineFunction2Flags::bit(preload_parent_flag, DefineFunction2Flags::PRELOAD_PARENT)
            | DefineFunction2Flags::bit(preload_root_flag, DefineFunction2Flags::PRELOAD_ROOT)
            | DefineFunction2Flags::bit(suppress_super_flag, DefineFunction2Flags::SUPPRESS_SUPER)
            | DefineFunction2Flags::bit(preload_super_flag, DefineFunction2Flags::PRELOAD_SUPER)
            | DefineFunction2Flags::bit(
                suppress_arguments_flag,
                DefineFunction2Flags::SUPPRESS_ARGUMENTS,
            )
            | DefineFunction2Flags::bit(
                preload_arguments_flag,
                DefineFunction2Flags::PRELOAD_ARGUMENTS,
            )
            | DefineFunction2Flags::bit(suppress_this_flag, DefineFunction2Flags::SUPPRESS_THIS)
            | DefineFunction2Flags::bit(preload_this_flag, DefineFunction2Flags::PRELOAD_THIS)
            | DefineFunction2Flags::bit(preload_global_flag, DefineFunction2Flags::PRELOAD_GLOBAL),
        register_count,
        0,
        param_names,
        param_registers,
        charset,
    )))
}
