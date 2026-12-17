// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text parsing of the port of
//! `com.jpexs.decompiler.flash.importers.amf.amf3.Amf3Importer`
//! (`parseObject`/`parseArray`/`map`/`value`/`expected`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::amf::amf3::types::basic_type::BasicType;
use crate::flash::importers::amf::amf_lexer::AmfLexer;
use crate::flash::importers::amf::amf_parse_exception::AmfParseException;
use crate::flash::importers::amf::parsed_symbol::{ParsedSymbol, ParsedSymbolValue};
use crate::flash::importers::amf::symbol_type::SymbolType;

use super::super::js_value::{JsObject, JsValue};

type ObjectTable = HashMap<String, JsValue>;

fn expected(
    lexer: &AmfLexer,
    symbol: &ParsedSymbol,
    expected_types: &[SymbolType],
) -> Result<(), AmfParseException> {
    // Java also compares symbol groups, but every caller
    // passes SymbolTypes only.
    let found = expected_types.contains(&symbol.symbol_type);
    if !found {
        let exp_str = expected_types
            .iter()
            .map(|e| e.name().to_string())
            .collect::<Vec<_>>()
            .join(" or ");
        return Err(AmfParseException::new(
            &format!("{} expected but {} found", exp_str, symbol.symbol_type),
            lexer.yyline(),
        ));
    }
    Ok(())
}

fn expected_type(
    lexer: &mut AmfLexer,
    expected_types: &[SymbolType],
) -> Result<ParsedSymbol, AmfParseException> {
    let symbol = lexer.lex();
    expected(lexer, &symbol, expected_types)?;
    Ok(symbol)
}

/// Parses a JS array (Java `parseArray`).
pub fn parse_array(
    lexer: &mut AmfLexer,
    objects_table: &mut ObjectTable,
) -> Result<JsValue, AmfParseException> {
    expected_type(lexer, &[SymbolType::BracketOpen])?;
    let mut values: Vec<JsValue> = Vec::new();
    let mut symbol = lexer.lex();
    if !symbol.is_type(&[SymbolType::BracketClose]) {
        lexer.pushback(symbol);
        values.push(parse_value(lexer, objects_table)?);
        symbol = lexer.lex();
        while symbol.is_type(&[SymbolType::Comma]) {
            values.push(parse_value(lexer, objects_table)?);
            symbol = lexer.lex();
        }
    }
    expected(lexer, &symbol, &[SymbolType::BracketClose])?;
    Ok(JsValue::Array(Rc::new(RefCell::new(values))))
}

/// Parses a JS object (Java `parseObject`).
pub fn parse_object(
    lexer: &mut AmfLexer,
    objects_table: &mut ObjectTable,
) -> Result<JsValue, AmfParseException> {
    expected_type(lexer, &[SymbolType::CurlyOpen])?;
    let object = Rc::new(RefCell::new(JsObject::new()));
    let mut symbol = lexer.lex();
    if !symbol.is_type(&[SymbolType::CurlyClose]) {
        lexer.pushback(symbol);
        loop {
            let key = parse_value(lexer, objects_table)?;
            expected_type(lexer, &[SymbolType::Colon])?;
            let value = parse_value(lexer, objects_table)?;
            object.borrow_mut().put(key, value);
            symbol = lexer.lex();
            if !symbol.is_type(&[SymbolType::Comma]) {
                break;
            }
        }
    }
    lexer.pushback(symbol);
    expected_type(lexer, &[SymbolType::CurlyClose])?;
    Ok(JsValue::Object(object))
}

/// Parses one value (Java `value`).
pub fn parse_value(
    lexer: &mut AmfLexer,
    objects_table: &mut ObjectTable,
) -> Result<JsValue, AmfParseException> {
    let symbol = lexer.lex();
    match symbol.symbol_type {
        SymbolType::CurlyOpen => {
            lexer.pushback(symbol);
            parse_object(lexer, objects_table)
        }
        SymbolType::BracketOpen => {
            lexer.pushback(symbol);
            parse_array(lexer, objects_table)
        }
        SymbolType::String => Ok(match symbol.value {
            ParsedSymbolValue::Text(text) => JsValue::Str(text),
            _ => JsValue::Str(String::new()),
        }),
        SymbolType::Double => Ok(match symbol.value {
            ParsedSymbolValue::Double(value) => JsValue::Double(value),
            _ => JsValue::Double(0.0),
        }),
        SymbolType::Integer => Ok(match symbol.value {
            ParsedSymbolValue::Int(value) => JsValue::Int(value),
            _ => JsValue::Int(0),
        }),
        SymbolType::Undefined => Ok(JsValue::Basic(BasicType::Undefined)),
        SymbolType::Null => Ok(JsValue::Basic(BasicType::Null)),
        SymbolType::Unknown => Ok(JsValue::Basic(BasicType::Unknown)),
        SymbolType::True => Ok(JsValue::Bool(true)),
        SymbolType::False => Ok(JsValue::Bool(false)),
        SymbolType::Reference => Ok(match symbol.value {
            ParsedSymbolValue::Text(text) => JsValue::Ref(text),
            _ => JsValue::Ref(String::new()),
        }),
        _ => Err(AmfParseException::new(
            &format!("Unexpected symbol: {symbol}"),
            lexer.yyline(),
        )),
    }
}

/// Parses a string map (Java `map`).
pub fn parse_map(
    lexer: &mut AmfLexer,
    objects_table: &mut ObjectTable,
) -> Result<Vec<(String, JsValue)>, AmfParseException> {
    let mut result: Vec<(String, JsValue)> = Vec::new();
    expected_type(lexer, &[SymbolType::CurlyOpen])?;
    let mut symbol = lexer.lex();
    loop {
        if !symbol.is_type(&[SymbolType::String]) {
            break;
        }
        let key = match &symbol.value {
            ParsedSymbolValue::Text(text) => text.clone(),
            _ => String::new(),
        };
        expected_type(lexer, &[SymbolType::Colon])?;
        let value = parse_value(lexer, objects_table)?;
        result.push((key, value));
        symbol = lexer.lex();
        if symbol.symbol_type != SymbolType::Comma {
            break;
        }
    }
    expected(lexer, &symbol, &[SymbolType::CurlyClose])?;
    Ok(result)
}
