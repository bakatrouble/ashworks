// SPDX-License-Identifier: LGPL-3.0-or-later
//! Materialization of resolved importer trees; split from
//! `resolve` for the 400-line layout limit. Behavior per
//! `Amf3Importer.java` (see `resolve` module doc).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::list_map::ListMap;
use crate::flash::amf::amf3::traits::Traits;
use crate::flash::amf::amf3::types::array_type::ArrayType;
use crate::flash::amf::amf3::types::basic_type::BasicType;
use crate::flash::amf::amf3::types::byte_array_type::ByteArrayType;
use crate::flash::amf::amf3::types::date_type::DateType;
use crate::flash::amf::amf3::types::dictionary_type::DictionaryType;
use crate::flash::amf::amf3::types::object_type::ObjectType;
use crate::flash::amf::amf3::types::vector_double_type::VectorDoubleType;
use crate::flash::amf::amf3::types::vector_int_type::VectorIntType;
use crate::flash::amf::amf3::types::vector_object_type::VectorObjectType;
use crate::flash::amf::amf3::types::vector_uint_type::VectorUIntType;
use crate::flash::amf::amf3::types::xml_doc_type::XmlDocType;
use crate::flash::amf::amf3::types::xml_type::XmlType;
use crate::flash::importers::amf::amf_parse_exception::AmfParseException;

use super::super::js_value::{JsObject, JsValue};
use super::ImportedValue;
use super::resolve::{memo_key, str_key};

fn memo_get(memo: &[(usize, Amf3Value)], key: usize) -> Option<Amf3Value> {
    memo.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
}

fn memo_insert(memo: &mut Vec<(usize, Amf3Value)>, key: usize, value: Amf3Value) {
    memo.push((key, value));
}

fn materialize_amf(
    value: &JsValue,
    memo: &mut Vec<(usize, Amf3Value)>,
) -> Result<Amf3Value, AmfParseException> {
    match materialize(value, memo)? {
        ImportedValue::Amf(amf) => Ok(amf),
        ImportedValue::Raw(raw) => Err(AmfParseException::new(
            &format!("Unsupported imported value: {raw}"),
            0,
        )),
    }
}

fn materialize_members(
    object: &Rc<RefCell<JsObject>>,
    memo: &mut Vec<(usize, Amf3Value)>,
) -> Result<ListMap<String, Amf3Value>, AmfParseException> {
    let mut ret: ListMap<String, Amf3Value> = ListMap::new();
    let borrowed = object.borrow();
    for (key, member) in borrowed.get_string_mapped() {
        ret.put(key, materialize_amf(&member, memo)?);
    }
    Ok(ret)
}

/// Converts a resolved tree node to an AMF value (Java
/// typed conversions in `resolveObjects`).
pub(crate) fn materialize(
    value: &JsValue,
    memo: &mut Vec<(usize, Amf3Value)>,
) -> Result<ImportedValue, AmfParseException> {
    if let Some(existing) = memo_key(value).and_then(|key| memo_get(memo, key)) {
        return Ok(ImportedValue::Amf(existing));
    }
    match value {
        JsValue::Str(text) => Ok(ImportedValue::Amf(Amf3Value::Str(text.clone()))),
        JsValue::Int(item) => Ok(ImportedValue::Amf(Amf3Value::Int(*item))),
        JsValue::Double(item) => Ok(ImportedValue::Amf(Amf3Value::Double(*item))),
        JsValue::Bool(item) => Ok(ImportedValue::Amf(Amf3Value::Bool(*item))),
        JsValue::Basic(basic) => Ok(ImportedValue::Amf(Amf3Value::Basic(*basic))),
        JsValue::Ref(id) => Err(AmfParseException::new(
            &format!("Reference to undefined object: #{id}"),
            0,
        )),
        JsValue::Array(_) => Ok(ImportedValue::Raw(value.clone())),
        JsValue::Object(object) => materialize_object(value, object, memo),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "branch-per-type conversions resolve switch; (double) cast on date millis"
)]
fn materialize_object(
    value: &JsValue,
    object: &Rc<RefCell<JsObject>>,
    memo: &mut Vec<(usize, Amf3Value)>,
) -> Result<ImportedValue, AmfParseException> {
    let key = memo_key(value).unwrap_or(0);
    let type_str = {
        let borrowed = object.borrow();
        if !borrowed.contains_key(&str_key("type")) {
            return Ok(ImportedValue::Raw(value.clone()));
        }
        borrowed.get_string("type")?
    };
    match type_str.as_str() {
        "Date" => {
            let date_str = object.borrow().get_string("value")?;
            let millis = parse_date_millis(&date_str).ok_or_else(|| {
                AmfParseException::new(&format!("Invalid date format: {date_str}"), 0)
            })?;
            let amf = Amf3Value::Date(Rc::new(RefCell::new(DateType::new(millis as f64))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        "XML" => {
            let text = object.borrow().get_string("value")?;
            let amf = Amf3Value::Xml(Rc::new(RefCell::new(XmlType::new(text))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        "XMLDocument" => {
            let text = object.borrow().get_string("value")?;
            let amf = Amf3Value::XmlDoc(Rc::new(RefCell::new(XmlDocType::new(text))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        other => materialize_object_rest(value, object, memo, key, other),
    }
}

/// Remaining type arms of [`materialize_object`].
fn materialize_object_rest(
    value: &JsValue,
    object: &Rc<RefCell<JsObject>>,
    memo: &mut Vec<(usize, Amf3Value)>,
    key: usize,
    type_str: &str,
) -> Result<ImportedValue, AmfParseException> {
    match type_str {
        "Object" => {
            if object.borrow().contains_key(&str_key("serialized")) {
                // Java TODO branch: result stays the raw object.
                return Ok(ImportedValue::Raw(value.clone()));
            }
            let (class_name, dynamic, sealed_names) = {
                let borrowed = object.borrow();
                let sealed = borrowed.get_js_object("sealedMembers")?;
                let names = sealed.borrow().string_keys();
                (
                    borrowed.get_string("className")?,
                    borrowed.get_boolean("dynamic")?,
                    names,
                )
            };
            let traits = Traits::new(&class_name, dynamic, sealed_names);
            let rc_object = Rc::new(RefCell::new(ObjectType::new(traits)));
            let amf = Amf3Value::Object(rc_object.clone());
            memo_insert(memo, key, amf.clone());
            let (sealed_members, dynamic_members) = {
                let borrowed = object.borrow();
                (
                    borrowed.get_js_object("sealedMembers")?,
                    borrowed.get_js_object("dynamicMembers")?,
                )
            };
            let sealed_map = materialize_members(&sealed_members, memo)?;
            let dynamic_map = materialize_members(&dynamic_members, memo)?;
            rc_object.borrow_mut().set_sealed_members(sealed_map);
            rc_object.borrow_mut().set_dynamic_members(dynamic_map);
            Ok(ImportedValue::Amf(amf))
        }
        "Array" => {
            let rc_array = Rc::new(RefCell::new(ArrayType::new(Vec::new(), ListMap::new())));
            let amf = Amf3Value::Array(rc_array.clone());
            memo_insert(memo, key, amf.clone());
            let (dense_node, assoc_node) = {
                let borrowed = object.borrow();
                (
                    borrowed.get_js_array("denseValues")?,
                    borrowed.get_js_object("associativeValues")?,
                )
            };
            let mut dense_values: Vec<Amf3Value> = Vec::new();
            for item in dense_node.borrow().iter() {
                dense_values.push(materialize_amf(item, memo)?);
            }
            let assoc_map = materialize_members(&assoc_node, memo)?;
            rc_array.borrow_mut().set_dense_values(dense_values);
            rc_array.borrow_mut().set_associative_values(assoc_map);
            Ok(ImportedValue::Amf(amf))
        }
        "Vector" => materialize_vector(value, object, memo),
        "ByteArray" => {
            let hex_text = object.borrow().get_string("value")?;
            let data = hex_to_byte_array(&hex_text);
            let amf = Amf3Value::ByteArray(Rc::new(RefCell::new(ByteArrayType::new(data))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        "Dictionary" => {
            let weak_keys = object.borrow().get_boolean("weakKeys")?;
            let rc_dict = Rc::new(RefCell::new(DictionaryType::new(weak_keys)));
            let amf = Amf3Value::Dictionary(rc_dict.clone());
            memo_insert(memo, key, amf.clone());
            let entries = object.borrow().get_js_array("entries")?;
            let entry_snapshot: Vec<JsValue> = entries.borrow().clone();
            for entry in &entry_snapshot {
                let JsValue::Object(entry_object) = entry else {
                    continue;
                };
                let (entry_key, entry_value) = {
                    let borrowed = entry_object.borrow();
                    (
                        borrowed.get(&str_key("key")),
                        borrowed.get(&str_key("value")),
                    )
                };
                let (Some(entry_key), Some(entry_value)) = (entry_key, entry_value) else {
                    continue;
                };
                let key_amf = materialize_amf(&entry_key, memo)?;
                let value_amf = materialize_amf(&entry_value, memo)?;
                rc_dict.borrow_mut().put(key_amf, value_amf);
            }
            Ok(ImportedValue::Amf(amf))
        }
        "Reference" => {
            let referenced_id = object.borrow().get_string("referencedId")?;
            Err(AmfParseException::new(
                &format!("Reference to undefined object: #{referenced_id}"),
                0,
            ))
        }
        "Undefined" => Ok(ImportedValue::Amf(Amf3Value::Basic(BasicType::Undefined))),
        other => Err(AmfParseException::new(
            &format!("Unknown object type: {other}"),
            0,
        )),
    }
}

fn materialize_vector(
    value: &JsValue,
    object: &Rc<RefCell<JsObject>>,
    memo: &mut Vec<(usize, Amf3Value)>,
) -> Result<ImportedValue, AmfParseException> {
    let key = memo_key(value).unwrap_or(0);
    let (fixed, subtype) = {
        let borrowed = object.borrow();
        (
            borrowed.get_boolean("fixed")?,
            borrowed.get_string("subtype")?,
        )
    };
    match subtype.as_str() {
        "int" => {
            let values = object.borrow().get_js_array_of_int("values")?;
            let amf =
                Amf3Value::VectorInt(Rc::new(RefCell::new(VectorIntType::new(fixed, values))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        "uint" => {
            let values = object.borrow().get_js_array_of_uint("values")?;
            let amf =
                Amf3Value::VectorUInt(Rc::new(RefCell::new(VectorUIntType::new(fixed, values))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        "Number" => {
            let values = object.borrow().get_js_array_of_number("values")?;
            let amf = Amf3Value::VectorDouble(Rc::new(RefCell::new(VectorDoubleType::new(
                fixed, values,
            ))));
            memo_insert(memo, key, amf.clone());
            Ok(ImportedValue::Amf(amf))
        }
        _ => {
            let rc_vector = Rc::new(RefCell::new(VectorObjectType::new(
                fixed,
                subtype.clone(),
                Vec::new(),
            )));
            let amf = Amf3Value::VectorObject(rc_vector.clone());
            memo_insert(memo, key, amf.clone());
            let values_node = object.borrow().get_js_array("values")?;
            let mut values: Vec<Amf3Value> = Vec::new();
            for item in values_node.borrow().iter() {
                values.push(materialize_amf(item, memo)?);
            }
            rc_vector.borrow_mut().set_values(values);
            Ok(ImportedValue::Amf(amf))
        }
    }
}

/// Java `Helper.hexToByteArray`: pairs of hex digits via
/// `Character.digit` (invalid digit yields -1 nibble).
fn hex_to_byte_array(text: &str) -> Vec<u8> {
    let chars: Vec<char> = text.chars().collect();
    let mut ret: Vec<u8> = Vec::with_capacity(chars.len() / 2);
    let mut i = 0;
    while i < chars.len() {
        let hi = java_digit(chars[i], 16);
        let lo = java_digit(chars[i + 1], 16);
        ret.push(u8::try_from(((hi << 4) + lo) & 0xff).unwrap_or(0));
        i += 2;
    }
    ret
}

fn java_digit(ch: char, radix: u32) -> i32 {
    let value = match ch {
        '0'..='9' => ch as u32 - '0' as u32,
        'a'..='z' => ch as u32 - 'a' as u32 + 10,
        'A'..='Z' => ch as u32 - 'A' as u32 + 10,
        _ => return -1,
    };
    if value < radix {
        value.cast_signed()
    } else {
        -1
    }
}

/// Parses `yyyy-MM-dd HH:mm:ss.SSS` (UTC; see exporter note on
/// time zones) to epoch milliseconds.
fn parse_date_millis(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 23 {
        return None;
    }
    let num = |range: std::ops::Range<usize>| -> Option<i64> { text.get(range)?.parse().ok() };
    if bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b' ')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
        || bytes.get(19) != Some(&b'.')
    {
        return None;
    }
    let year = num(0..4)?;
    let month = num(5..7)?;
    let day = num(8..10)?;
    let hour = num(11..13)?;
    let minute = num(14..16)?;
    let second = num(17..19)?;
    let milli = num(20..23)?;
    let days = days_from_civil(year, month, day);
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1_000 + milli)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Howard Hinnant's days-from-civil algorithm.
    let year_adj = if month <= 2 { year - 1 } else { year };
    let era = if year_adj >= 0 {
        year_adj
    } else {
        year_adj - 399
    } / 400;
    let year_of_era = year_adj - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
