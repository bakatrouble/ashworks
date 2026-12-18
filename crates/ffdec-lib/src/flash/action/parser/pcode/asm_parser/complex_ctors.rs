// SPDX-License-Identifier: LGPL-3.0-or-later
//! Multi-value and container FlasmLexer constructors for
//! `ASMParser` (ports of the `(FlasmLexer, ...)`
//! constructors on `ActionPush`, `ActionConstantPool`,
//! `ActionDefineFunction`, `ActionWith`,
//! `ActionDefineFunction2`, `ActionTry`,
//! `ActionDeobfuscateJump`, `ActionUnknown`; split of
//! `field_ctors` for the <400-line layout gate).

use std::sync::Arc;

use crate::flash::action::action::{Action, ActionBase};
use crate::flash::action::special::{ActionDeobfuscateJump, ActionUnknown};
use crate::flash::action::swf4::jump_if::ActionJump;
use crate::flash::action::swf4::push::{ActionPush, ConstantIndex, PushValue};
use crate::flash::action::swf5::ActionWith;
use crate::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction};
use crate::flash::action::swf7::field::ActionDefineFunction2;
use crate::flash::action::swf7::try_action::ActionTry;
use crate::flash::helpers::byte_array_range::ByteArrayRange;

use super::super::action_parse_exception::ActionParseException;
use super::super::asm_parsed_symbol::{ASMParsedSymbol, AsmSymbolValue};
use super::super::flasm_lexer::FlasmLexer;
use super::field_ctors::{
    lex_block_open, lex_boolean, lex_identifier, lex_long, lex_optional_comma, lex_string,
};

/// `ActionPush(FlasmLexer, constantPool, charset)`
/// (`ActionPush.java:308-329`).
pub(super) fn from_push(
    lexer: &mut FlasmLexer,
    constant_pool: &[String],
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let mut values = Vec::new();
    let mut count: i32 = 0;
    loop {
        let mut value_expected = false;
        let symb = lexer.lex()?;
        if symb.typ == ASMParsedSymbol::TYPE_COMMA {
            value_expected = true;
        } else {
            lexer.pushback(symb);
        }
        let Some(value) = parse_push_value(lexer, constant_pool, value_expected, count)? else {
            break;
        };
        count += 1;
        values.push(value);
    }
    Ok(Box::new(ActionPush {
        base: ActionBase::new(0x96, 0, charset),
        values,
        replacement: None,
        constant_pool: Some(constant_pool.to_vec()),
    }))
}

/// `ActionPush.parseValue` (`ActionPush.java:331-362`):
/// string values fold to `ConstantIndex` when the pool
/// already holds them; comments recurse upstream (loop
/// here); EOL/EOF ends or errors by expectation.
fn parse_push_value(
    lexer: &mut FlasmLexer,
    constant_pool: &[String],
    value_expected: bool,
    count: i32,
) -> Result<Option<PushValue>, ActionParseException> {
    loop {
        let symb = lexer.lex()?;
        match symb.typ {
            ASMParsedSymbol::TYPE_STRING => {
                let text = symb.as_str().unwrap_or_default().to_string();
                if let Some(index) = constant_pool.iter().position(|s| s == &text) {
                    let index = i32::try_from(index).unwrap_or(i32::MAX);
                    return Ok(Some(PushValue::Constant(ConstantIndex::new(index))));
                }
                return Ok(Some(PushValue::Str(text)));
            }
            ASMParsedSymbol::TYPE_FLOAT => {
                if let AsmSymbolValue::Float(value) = symb.value {
                    return Ok(Some(PushValue::Float(value)));
                }
            }
            ASMParsedSymbol::TYPE_DOUBLE => {
                if let AsmSymbolValue::Double(value) = symb.value {
                    return Ok(Some(PushValue::Double(value)));
                }
            }
            ASMParsedSymbol::TYPE_NULL => return Ok(Some(PushValue::Null)),
            ASMParsedSymbol::TYPE_UNDEFINED => return Ok(Some(PushValue::Undefined)),
            ASMParsedSymbol::TYPE_REGISTER => {
                if let AsmSymbolValue::Register(value) = symb.value {
                    return Ok(Some(PushValue::Register(value)));
                }
            }
            ASMParsedSymbol::TYPE_BOOLEAN => {
                if let AsmSymbolValue::Bool(value) = symb.value {
                    return Ok(Some(PushValue::Bool(value)));
                }
            }
            ASMParsedSymbol::TYPE_INTEGER => {
                if let AsmSymbolValue::Integer(value) = symb.value {
                    return Ok(Some(PushValue::Int(value)));
                }
            }
            ASMParsedSymbol::TYPE_CONSTANT => {
                if let AsmSymbolValue::Constant(value) = symb.value {
                    return Ok(Some(PushValue::Constant(value)));
                }
            }
            ASMParsedSymbol::TYPE_EOL | ASMParsedSymbol::TYPE_EOF => {
                if value_expected {
                    return Err(ActionParseException::new("Value expected", lexer.yyline()));
                }
                if count == 0 {
                    return Err(ActionParseException::new(
                        "Arguments expected",
                        lexer.yyline(),
                    ));
                }
                return Ok(None);
            }
            ASMParsedSymbol::TYPE_COMMENT => {
                // Java recurses with the same expectations.
                continue;
            }
            other => {
                return Err(ActionParseException::new(
                    format!(
                        "Arguments expected, {} {} found",
                        other,
                        symb.value.java_to_string()
                    ),
                    lexer.yyline(),
                ));
            }
        }
        // Unreachable value-shape fallthroughs above (the
        // lexer only produces the matched shapes).
        return Err(ActionParseException::new(
            format!(
                "Arguments expected, {} {} found",
                symb.typ,
                symb.value.java_to_string()
            ),
            lexer.yyline(),
        ));
    }
}

/// `ActionConstantPool(FlasmLexer, charset)`
/// (`ActionConstantPool.java:98-119`).
pub(super) fn from_constant_pool(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let mut constant_pool = Vec::new();
    let mut first = true;
    loop {
        let mut value_required = false;
        let mut symb = lexer.lex()?;
        if !first && symb.typ == ASMParsedSymbol::TYPE_COMMA {
            symb = lexer.lex()?;
            value_required = true;
        }
        if symb.typ == ASMParsedSymbol::TYPE_STRING {
            constant_pool.push(symb.as_str().unwrap_or_default().to_string());
        } else {
            if value_required {
                return Err(ActionParseException::new("String expected", lexer.yyline()));
            }
            lexer.pushback(symb);
            break;
        }
        first = false;
    }
    Ok(Box::new(ActionConstantPool::new(constant_pool, charset)))
}

/// `ActionDefineFunction(FlasmLexer, charset)`
/// (`ActionDefineFunction.java:134-145`); `codeSize` stays
/// 0 until `parseDivision` at the block end.
pub(super) fn from_define_function(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let function_name = lex_string(lexer)?;
    lex_optional_comma(lexer)?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the lexed long"
    )]
    let num_params = lex_long(lexer)? as i32;
    let mut param_names = Vec::new();
    for _ in 0..num_params {
        lex_optional_comma(lexer)?;
        param_names.push(lex_string(lexer)?);
    }
    lex_block_open(lexer)?;
    Ok(Box::new(ActionDefineFunction::new(
        &function_name,
        param_names,
        0,
        charset,
    )))
}

/// `ActionWith(FlasmLexer, charset)` (`ActionWith.java:110-113`).
pub(super) fn from_with(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    lex_block_open(lexer)?;
    Ok(Box::new(ActionWith::new(0, charset)))
}

/// `ActionDefineFunction2(FlasmLexer, charset)`
/// (`ActionDefineFunction2.java:230-262`); `codeSize`
/// stays 0 until `parseDivision`.
#[allow(
    clippy::too_many_lines,
    reason = "Java constructor is a straight-line field sequence"
)]
pub(super) fn from_define_function2(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let function_name = lex_string(lexer)?;
    lex_optional_comma(lexer)?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the lexed long"
    )]
    let num_params = lex_long(lexer)? as i32;
    lex_optional_comma(lexer)?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the lexed long"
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
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the lexed long"
        )]
        let register = lex_long(lexer)? as i32;
        param_registers.push(register);
        lex_optional_comma(lexer)?;
        param_names.push(lex_string(lexer)?);
    }
    lex_block_open(lexer)?;
    Ok(Box::new(ActionDefineFunction2::new(
        &function_name,
        preload_parent_flag,
        preload_root_flag,
        suppress_super_flag,
        preload_super_flag,
        suppress_arguments_flag,
        preload_arguments_flag,
        suppress_this_flag,
        preload_this_flag,
        preload_global_flag,
        register_count,
        0,
        param_names,
        param_registers,
        charset,
    )))
}

/// `ActionTry(FlasmLexer, version, charset)`
/// (`ActionTry.java:219-236`): string/register catch
/// target then block open, or a bare block open.
pub(super) fn from_try(
    lexer: &mut FlasmLexer,
    version: i32,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let symb = lexer.lex()?;
    let (catch_in_register_flag, catch_name, catch_register) = match symb.typ {
        ASMParsedSymbol::TYPE_STRING => (
            false,
            Some(symb.as_str().unwrap_or_default().to_string()),
            0,
        ),
        ASMParsedSymbol::TYPE_REGISTER => {
            let register = match symb.value {
                AsmSymbolValue::Register(value) => value.number,
                _ => 0,
            };
            (true, None, register)
        }
        ASMParsedSymbol::TYPE_BLOCK_START => {
            return Ok(Box::new(ActionTry::new(
                false, false, false, None, 0, 0, 0, 0, version, charset,
            )));
        }
        _ => {
            return Err(ActionParseException::new(
                "Unknown symbol after Try",
                lexer.yyline(),
            ));
        }
    };
    lex_block_open(lexer)?;
    Ok(Box::new(ActionTry::new(
        catch_in_register_flag,
        false,
        false,
        catch_name,
        catch_register,
        0,
        0,
        0,
        version,
        charset,
    )))
}

/// `ActionDeobfuscateJump(FlasmLexer, charset)`
/// (`ActionDeobfuscateJump.java:47-49` delegating to
/// `ActionJump(FlasmLexer, charset)`,
/// `ActionJump.java:150-153`: super length 2, identifier
/// lexed, offset still 0).
pub(super) fn from_deobfuscate_jump(
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let identifier = lex_identifier(lexer)?;
    let mut jump = ActionJump::new(0, charset);
    jump.identifier = Some(identifier);
    Ok(Box::new(ActionDeobfuscateJump { jump }))
}

/// `ActionUnknown(actionCode, FlasmLexer, charset)`
/// (`ActionUnknown.java:84-106`): comma-separated byte
/// values until a non-integer token (pushed back).
pub(super) fn from_unknown(
    action_code: i32,
    lexer: &mut FlasmLexer,
    charset: &str,
) -> Result<Box<dyn Action>, ActionParseException> {
    let mut data: Vec<u8> = Vec::new();
    let mut symbol = lexer.lex()?;
    while symbol.typ == ASMParsedSymbol::TYPE_INTEGER {
        let value = symbol.as_integer().unwrap_or_default();
        if action_code < 0x80 {
            return Err(ActionParseException::new(
                "Short actions cannot have data",
                lexer.yyline(),
            ));
        }
        if !(0..=0xFF).contains(&value) {
            return Err(ActionParseException::new(
                "Byte value expected",
                lexer.yyline(),
            ));
        }
        // Range-checked above (0..=0xFF).
        data.push(u8::try_from(value).unwrap_or_default());
        symbol = lexer.lex()?;
        if symbol.typ == ASMParsedSymbol::TYPE_COMMA {
            symbol = lexer.lex()?;
            if symbol.typ != ASMParsedSymbol::TYPE_INTEGER {
                return Err(ActionParseException::new(
                    "Byte value expected",
                    lexer.yyline(),
                ));
            }
        }
    }
    lexer.pushback(symbol);
    Ok(Box::new(ActionUnknown {
        base: ActionBase::new(action_code, 0, charset),
        unknown_data: ByteArrayRange::new(Arc::from(data)),
    }))
}
