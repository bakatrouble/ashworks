// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.importers.amf.amf3.Amf3Importer`
//! (entry points; parsing in `parse`, typed resolution and
//! materialization in `resolve`).
//!
//! Deviation: Java `stringToAmf` returns an untyped `Object`
//! which may be a raw `JsObject`/`JsArray` (serialized-object
//! TODO branch, untyped objects, plain arrays); the port
//! returns [`ImportedValue::Raw`] for those, matching Java
//! downstream behavior (`Amf3OutputStream.writeValue` rejects
//! them as unsupported).

pub mod materialize;
pub mod parse;
pub mod resolve;

use std::collections::HashMap;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::list_map::ListMap;
use crate::flash::importers::amf::amf_lexer::AmfLexer;
use crate::flash::importers::amf::amf_parse_exception::AmfParseException;

use super::js_value::JsValue;

/// Result of importing AMF3 text (Java `Object` return).
#[derive(Debug, Clone, PartialEq)]
pub enum ImportedValue {
    /// Converted AMF3 value.
    Amf(Amf3Value),
    /// Raw intermediate tree node Java would return as-is
    /// (JsObject/JsArray).
    Raw(JsValue),
}

fn empty_table() -> HashMap<String, JsValue> {
    HashMap::new()
}

/// Converts AMF3 text to a value (Java `stringToAmf`).
pub fn string_to_amf(altext: &str) -> Result<ImportedValue, AmfParseException> {
    let mut lexer = AmfLexer::new(altext);
    let mut objects_table = empty_table();
    let result = parse::parse_value(&mut lexer, &mut objects_table)?;
    let resolved = resolve::resolve_objects(&result, &mut objects_table, true, &lexer)?;
    let replaced = resolve::replace_refs(&resolved, &objects_table)?;
    let mut memo: Vec<(usize, Amf3Value)> = Vec::new();
    materialize::materialize(&replaced, &mut memo)
}

/// Converts AMF3 map text to a string map (Java
/// `stringToAmfMap`).
pub fn string_to_amf_map(
    altext: &str,
) -> Result<ListMap<String, ImportedValue>, AmfParseException> {
    let mut lexer = AmfLexer::new(altext);
    let mut objects_table = empty_table();
    let parsed = parse::parse_map(&mut lexer, &mut objects_table)?;
    let mut resolved: Vec<(String, JsValue)> = Vec::new();
    for (key, value) in &parsed {
        let one = resolve::resolve_objects(value, &mut objects_table, true, &lexer)?;
        resolved.push((key.clone(), one));
    }
    let mut result: ListMap<String, ImportedValue> = ListMap::new();
    // One shared memo preserves cross-value identity (Java
    // shares instances via the object table).
    let mut memo: Vec<(usize, Amf3Value)> = Vec::new();
    for (key, value) in &resolved {
        let replaced = resolve::replace_refs(value, &objects_table)?;
        let imported = materialize::materialize(&replaced, &mut memo)?;
        result.put(key.clone(), imported);
    }
    Ok(result)
}
