// SPDX-License-Identifier: LGPL-3.0-or-later
//! Typed resolution, reference replacement and
//! materialization of the port of
//! `com.jpexs.decompiler.flash.importers.amf.amf3.Amf3Importer`
//! (`resolveObjects`/`replaceReferences` plus the typed
//! conversions Java performs inside `resolveObjects`).
//!
//! Deviation: Java converts typed `JsObject`s to AMF types
//! during resolution and swaps references on the converted
//! tree; the port resolves/replaces on the intermediate
//! `JsValue` tree and materializes AMF values afterwards
//! (memoized on container identity, so sharing and cycles
//! survive). Raw subtrees (untyped objects, serialized
//! objects, plain arrays) are never reference-replaced,
//! mirroring Java's type-based `replaceReferences`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::importers::amf::amf_lexer::AmfLexer;
use crate::flash::importers::amf::amf_parse_exception::AmfParseException;

use super::super::js_value::{JsObject, JsValue};

type ObjectTable = HashMap<String, JsValue>;

pub(crate) fn str_key(key: &str) -> JsValue {
    JsValue::Str(key.to_string())
}

/// Resolves children of a typed object and registers its id
/// (Java `resolveObjects` typed branch side effects).
pub fn resolve_objects(
    value: &JsValue,
    objects_table: &mut ObjectTable,
    allow_typed_object: bool,
    lexer: &AmfLexer,
) -> Result<JsValue, AmfParseException> {
    match value {
        JsValue::Array(values) => {
            let mut ret: Vec<JsValue> = Vec::new();
            for item in values.borrow().iter() {
                ret.push(resolve_objects(item, objects_table, true, lexer)?);
            }
            Ok(JsValue::Array(Rc::new(RefCell::new(ret))))
        }
        JsValue::Object(object) => {
            if allow_typed_object {
                resolve_typed_object(value, object, objects_table, lexer)
            } else {
                let keys = object.borrow().key_set();
                for key in keys {
                    let member = object.borrow().get(&key);
                    let Some(member) = member else {
                        continue;
                    };
                    let resolved_key = resolve_objects(&key, objects_table, true, lexer)?;
                    let resolved_value = resolve_objects(&member, objects_table, true, lexer)?;
                    let mut borrowed = object.borrow_mut();
                    borrowed.remove(&key);
                    borrowed.put(resolved_key, resolved_value);
                }
                Ok(value.clone())
            }
        }
        _ => Ok(value.clone()),
    }
}

fn resolve_typed_object(
    value: &JsValue,
    object: &Rc<RefCell<JsObject>>,
    objects_table: &mut ObjectTable,
    lexer: &AmfLexer,
) -> Result<JsValue, AmfParseException> {
    let borrowed = object.borrow();
    if !borrowed.contains_key(&str_key("type")) {
        return Ok(value.clone());
    }
    let type_str = borrowed.get_string("type")?;
    let id = if borrowed.contains_key(&str_key("id")) {
        Some(borrowed.get_string("id")?)
    } else {
        None
    };
    match type_str.as_str() {
        "Date" | "XML" | "XMLDocument" | "ByteArray" | "Reference" | "Undefined" => {}
        "Object" => {
            if !borrowed.contains_key(&str_key("serialized")) {
                drop(borrowed);
                resolve_member(object, "sealedMembers", objects_table, lexer)?;
                resolve_member(object, "dynamicMembers", objects_table, lexer)?;
            }
        }
        "Array" => {
            drop(borrowed);
            resolve_member(object, "denseValues", objects_table, lexer)?;
            resolve_member(object, "associativeValues", objects_table, lexer)?;
        }
        "Vector" => {
            drop(borrowed);
            resolve_member(object, "values", objects_table, lexer)?;
        }
        "Dictionary" => {
            drop(borrowed);
            resolve_dictionary_entries(object, objects_table, lexer)?;
        }
        other => {
            return Err(AmfParseException::new(
                &format!("Unknown object type: {other}"),
                lexer.yyline(),
            ));
        }
    }
    if let Some(id) = id {
        objects_table.insert(id, value.clone());
    }
    Ok(value.clone())
}

fn resolve_member(
    object: &Rc<RefCell<JsObject>>,
    key: &str,
    objects_table: &mut ObjectTable,
    lexer: &AmfLexer,
) -> Result<(), AmfParseException> {
    let member = object.borrow().get(&str_key(key));
    let Some(member) = member else {
        return Ok(());
    };
    let resolved = resolve_objects(&member, objects_table, false, lexer)?;
    object.borrow_mut().put(str_key(key), resolved);
    Ok(())
}

fn resolve_dictionary_entries(
    object: &Rc<RefCell<JsObject>>,
    objects_table: &mut ObjectTable,
    lexer: &AmfLexer,
) -> Result<(), AmfParseException> {
    let entries = object.borrow().get_js_array("entries")?;
    let entry_values: Vec<JsValue> = entries.borrow().clone();
    for entry in &entry_values {
        let JsValue::Object(entry_object) = entry else {
            return Err(AmfParseException::new(
                "Invalid dictionary entry",
                lexer.yyline(),
            ));
        };
        resolve_member(entry_object, "key", objects_table, lexer)?;
        resolve_member(entry_object, "value", objects_table, lexer)?;
    }
    Ok(())
}

/// Replaces references (Java `replaceReferences` adapted to
/// the intermediate tree; see module doc).
pub fn replace_refs(
    value: &JsValue,
    objects_table: &ObjectTable,
) -> Result<JsValue, AmfParseException> {
    replace_value(value, objects_table)
}

fn lookup_ref(objects_table: &ObjectTable, id: &str) -> Result<JsValue, AmfParseException> {
    match objects_table.get(id) {
        Some(target) => Ok(target.clone()),
        None => Err(AmfParseException::new(
            &format!("Reference to undefined object: #{id}"),
            0,
        )),
    }
}

/// Replaces a member-container value (sealed/dynamic/
/// associative maps, entry objects, dense/value arrays):
/// untyped container objects recurse into their values,
/// mirroring Java's post-conversion member maps.
fn replace_member(
    value: &JsValue,
    objects_table: &ObjectTable,
) -> Result<JsValue, AmfParseException> {
    match value {
        JsValue::Object(object) => {
            let snapshot: Vec<(JsValue, JsValue)> = object.borrow().entries().to_vec();
            let mut rebuilt: Vec<(JsValue, JsValue)> = Vec::new();
            for (key, member) in snapshot {
                rebuilt.push((key, replace_value(&member, objects_table)?));
            }
            object.borrow_mut().entries_mut().clone_from(&rebuilt);
            Ok(value.clone())
        }
        JsValue::Array(values) => {
            let mut borrowed = values.borrow_mut();
            for slot in borrowed.iter_mut() {
                *slot = replace_member(slot, objects_table)?;
            }
            Ok(value.clone())
        }
        _ => replace_value(value, objects_table),
    }
}

fn is_serialized_object(object: &Rc<RefCell<JsObject>>) -> bool {
    let borrowed = object.borrow();
    matches!(borrowed.get_string("type"), Ok(type_str) if type_str == "Object")
        && borrowed.contains_key(&str_key("serialized"))
}

fn replace_value(
    value: &JsValue,
    objects_table: &ObjectTable,
) -> Result<JsValue, AmfParseException> {
    match value {
        JsValue::Ref(id) => lookup_ref(objects_table, id),
        JsValue::Array(values) => {
            let mut borrowed = values.borrow_mut();
            for slot in borrowed.iter_mut() {
                *slot = replace_member(slot, objects_table)?;
            }
            Ok(value.clone())
        }
        JsValue::Object(object) => {
            let type_str = {
                let borrowed = object.borrow();
                if !borrowed.contains_key(&str_key("type")) {
                    // Untyped object: Java raw result, untouched.
                    return Ok(value.clone());
                }
                borrowed.get_string("type")?
            };
            if type_str == "Object" && is_serialized_object(object) {
                // Java serialized TODO branch: result stays raw.
                return Ok(value.clone());
            }
            if type_str == "Reference" {
                let referenced_id = object.borrow().get_string("referencedId")?;
                return lookup_ref(objects_table, &referenced_id);
            }
            let snapshot: Vec<(JsValue, JsValue)> = object.borrow().entries().to_vec();
            let mut rebuilt: Vec<(JsValue, JsValue)> = Vec::new();
            for (key, member) in snapshot {
                rebuilt.push((key, replace_member(&member, objects_table)?));
            }
            object.borrow_mut().entries_mut().clone_from(&rebuilt);
            Ok(value.clone())
        }
        _ => Ok(value.clone()),
    }
}

pub(crate) fn memo_key(value: &JsValue) -> Option<usize> {
    match value {
        JsValue::Array(values) => Some(Rc::as_ptr(values).cast::<u8>() as usize),
        JsValue::Object(object) => Some(Rc::as_ptr(object).cast::<u8>() as usize),
        _ => None,
    }
}
