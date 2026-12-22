// SPDX-License-Identifier: LGPL-3.0-or-later
//! `writeValue` dispatch of the port of
//! `com.jpexs.decompiler.flash.amf.amf3.Amf3OutputStream`
//! (Java `Amf3OutputStream.java:290-472`).
//!
//! Faithful quirks preserved:
//! - `UNKNOWN` values write nothing (Java `BasicType.UNKNOWN`
//!   branch falls through with no marker);
//! - `VectorInt` payloads encode via `writeU32` (Java
//!   `Amf3OutputStream.java:399-402`), same as `VectorUInt`;
//! - object sealed/dynamic member loops run even for
//!   externalized objects (Java `writeObject` tail).

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::marker;
use crate::flash::amf::amf3::no_serializer_exists_exception::NoSerializerExistsException;
use crate::flash::amf::amf3::object_type_serialize_handler::Serializers;
use crate::flash::amf::amf3::traits::Traits;
use crate::flash::amf::amf3::types::basic_type::BasicType;

use super::{Amf3OutputStream, Amf3WriteError, Amf3WriteResult, count_i64};
use crate::flash::amf::amf3::types::array_type::ArrayType;
use crate::flash::amf::amf3::types::object_type::ObjectType;

const NO_REFERENCE_FLAG: i64 = 1;
const NO_TRAIT_REFERENCE_FLAG: i64 = 2;
const TRAIT_EXT_FLAG: i64 = 4;
const DYNAMIC_FLAG: i64 = 8;

fn write_byte_array(
    out: &mut Amf3OutputStream,
    data: &[u8],
    value: &Amf3Value,
    object_table: &mut Vec<Amf3Value>,
) {
    if let Some(index) = Amf3Value::instance_index(object_table, value) {
        out.write_u29(count_i64(index) << 1);
    } else {
        object_table.push(value.clone());
        out.write_u29((count_i64(data.len()) << 1) | NO_REFERENCE_FLAG);
        out.write_bytes(data);
    }
}

fn write_array(
    out: &mut Amf3OutputStream,
    value: &Amf3Value,
    array: &std::rc::Rc<std::cell::RefCell<ArrayType>>,
    serializers: &Serializers,
    string_table: &mut Vec<String>,
    traits_table: &mut Vec<Traits>,
    object_table: &mut Vec<Amf3Value>,
) -> Amf3WriteResult<()> {
    if let Some(index) = Amf3Value::instance_index(object_table, value) {
        out.write_u29(count_i64(index) << 1);
        return Ok(());
    }
    object_table.push(value.clone());
    let (dense_values, associative) = {
        let borrowed = array.borrow();
        (
            borrowed.get_dense_values(),
            borrowed.get_associative_values(),
        )
    };
    out.write_u29((count_i64(dense_values.len()) << 1) | NO_REFERENCE_FLAG);
    for (key, member) in associative.entry_set() {
        out.write_utf8_vr(&key, string_table);
        out.write_value_full(
            member,
            serializers,
            string_table,
            traits_table,
            object_table,
        )?;
    }
    out.write_utf8_vr("", string_table);
    for member in &dense_values {
        out.write_value_full(
            member,
            serializers,
            string_table,
            traits_table,
            object_table,
        )?;
    }
    Ok(())
}

fn write_object(
    out: &mut Amf3OutputStream,
    value: &Amf3Value,
    object: &std::rc::Rc<std::cell::RefCell<ObjectType>>,
    serializers: &Serializers,
    string_table: &mut Vec<String>,
    traits_table: &mut Vec<Traits>,
    object_table: &mut Vec<Amf3Value>,
) -> Amf3WriteResult<()> {
    if let Some(index) = Amf3Value::instance_index(object_table, value) {
        out.write_u29(count_i64(index) << 1);
        return Ok(());
    }
    object_table.push(value.clone());
    let (traits, is_serialized, sealed_keys, dynamic_keys) = {
        let borrowed = object.borrow();
        (
            borrowed.get_traits().clone(),
            borrowed.is_serialized(),
            borrowed.sealed_members_key_set(),
            borrowed.dynamic_members_key_set(),
        )
    };
    match traits_table.iter().position(|entry| entry == &traits) {
        Some(traits_index) => {
            out.write_u29((count_i64(traits_index) << 2) | NO_REFERENCE_FLAG);
        }
        None => {
            if is_serialized {
                out.write_u29(NO_REFERENCE_FLAG | NO_TRAIT_REFERENCE_FLAG | TRAIT_EXT_FLAG);
                out.write_utf8_vr(object.borrow().get_class_name(), string_table);
                let class_name = object.borrow().get_class_name().to_string();
                if let Some(handler) = serializers.get(&class_name) {
                    let members = object.borrow().get_serialized_members();
                    handler.write_object(&members, out.out_mut())?;
                } else if let Some(data) = object.borrow().get_serialized_data() {
                    let data = data.to_vec();
                    out.write_bytes(&data);
                } else {
                    return Err(Amf3WriteError::no_serializer(
                        NoSerializerExistsException::new(&class_name, None),
                    ));
                }
            } else {
                traits_table.push(traits.clone());
                let dynamic_flag = if traits.is_dynamic() { DYNAMIC_FLAG } else { 0 };
                out.write_u29(
                    (count_i64(sealed_keys.len()) << 4)
                        | NO_REFERENCE_FLAG
                        | NO_TRAIT_REFERENCE_FLAG
                        | dynamic_flag,
                );
                out.write_utf8_vr(object.borrow().get_class_name(), string_table);
                for key in &sealed_keys {
                    out.write_utf8_vr(key, string_table);
                }
            }
        }
    }
    for key in &sealed_keys {
        let member = object
            .borrow()
            .get_sealed_member(key)
            .cloned()
            .unwrap_or_else(Amf3Value::unknown);
        out.write_value_full(
            &member,
            serializers,
            string_table,
            traits_table,
            object_table,
        )?;
    }
    if traits.is_dynamic() {
        for key in &dynamic_keys {
            out.write_utf8_vr(key, string_table);
            let member = object
                .borrow()
                .get_dynamic_member(key)
                .cloned()
                .unwrap_or_else(Amf3Value::unknown);
            out.write_value_full(
                &member,
                serializers,
                string_table,
                traits_table,
                object_table,
            )?;
        }
        out.write_utf8_vr("", string_table);
    }
    Ok(())
}

/// Writes one AMF3 value (Java `writeValue` body).
#[expect(
    clippy::too_many_lines,
    reason = "flat dispatch kept together so every case is auditable in one place"
)]
pub fn write_value(
    out: &mut Amf3OutputStream,
    value: &Amf3Value,
    serializers: &Serializers,
    string_table: &mut Vec<String>,
    traits_table: &mut Vec<Traits>,
    object_table: &mut Vec<Amf3Value>,
) -> Amf3WriteResult<()> {
    match value {
        Amf3Value::Basic(BasicType::Undefined) => out.write_u8(marker::UNDEFINED),
        Amf3Value::Basic(BasicType::Null) => out.write_u8(marker::NULL),
        Amf3Value::Basic(BasicType::Unknown) => {}
        Amf3Value::Bool(false) => out.write_u8(marker::FALSE),
        Amf3Value::Bool(true) => out.write_u8(marker::TRUE),
        Amf3Value::Int(int_value) => {
            out.write_u8(marker::INTEGER);
            out.write_u29(*int_value);
        }
        Amf3Value::Double(double_value) => {
            out.write_u8(marker::DOUBLE);
            out.write_double(*double_value);
        }
        Amf3Value::Str(text) => {
            out.write_u8(marker::STRING);
            out.write_utf8_vr(text, string_table);
        }
        Amf3Value::XmlDoc(xml_doc) => {
            out.write_u8(marker::XML_DOC);
            let data = xml_doc.borrow().get_data().to_string();
            write_byte_array(out, data.as_bytes(), value, object_table);
        }
        Amf3Value::Date(date) => {
            out.write_u8(marker::DATE);
            if let Some(index) = Amf3Value::instance_index(object_table, value) {
                out.write_u29(count_i64(index) << 1);
            } else {
                object_table.push(value.clone());
                out.write_u29(NO_REFERENCE_FLAG);
                out.write_double(date.borrow().get_val());
            }
        }
        Amf3Value::Array(array) => {
            out.write_u8(marker::ARRAY);
            write_array(
                out,
                value,
                array,
                serializers,
                string_table,
                traits_table,
                object_table,
            )?;
        }
        Amf3Value::Object(object) => {
            out.write_u8(marker::OBJECT);
            write_object(
                out,
                value,
                object,
                serializers,
                string_table,
                traits_table,
                object_table,
            )?;
        }
        Amf3Value::Xml(xml) => {
            out.write_u8(marker::XML);
            let data = xml.borrow().get_data().to_string();
            write_byte_array(out, data.as_bytes(), value, object_table);
        }
        Amf3Value::ByteArray(byte_array) => {
            out.write_u8(marker::BYTE_ARRAY);
            let data = byte_array.borrow().get_data().to_vec();
            write_byte_array(out, &data, value, object_table);
        }
        Amf3Value::VectorInt(vector) => {
            out.write_u8(marker::VECTOR_INT);
            if let Some(index) = Amf3Value::instance_index(object_table, value) {
                out.write_u29(count_i64(index) << 1);
            } else {
                object_table.push(value.clone());
                let (fixed, values) = {
                    let borrowed = vector.borrow();
                    (borrowed.is_fixed(), borrowed.get_values().to_vec())
                };
                out.write_u29((count_i64(values.len()) << 1) | NO_REFERENCE_FLAG);
                out.write_u8(u8::from(fixed));
                for item in values {
                    out.write_u32(item);
                }
            }
        }
        Amf3Value::VectorUInt(vector) => {
            out.write_u8(marker::VECTOR_UINT);
            if let Some(index) = Amf3Value::instance_index(object_table, value) {
                out.write_u29(count_i64(index) << 1);
            } else {
                object_table.push(value.clone());
                let (fixed, values) = {
                    let borrowed = vector.borrow();
                    (borrowed.is_fixed(), borrowed.get_values().to_vec())
                };
                out.write_u29((count_i64(values.len()) << 1) | NO_REFERENCE_FLAG);
                out.write_u8(u8::from(fixed));
                for item in values {
                    out.write_u32(item);
                }
            }
        }
        Amf3Value::VectorDouble(vector) => {
            out.write_u8(marker::VECTOR_DOUBLE);
            if let Some(index) = Amf3Value::instance_index(object_table, value) {
                out.write_u29(count_i64(index) << 1);
            } else {
                object_table.push(value.clone());
                let (fixed, values) = {
                    let borrowed = vector.borrow();
                    (borrowed.is_fixed(), borrowed.get_values().to_vec())
                };
                out.write_u29((count_i64(values.len()) << 1) | NO_REFERENCE_FLAG);
                out.write_u8(u8::from(fixed));
                for item in values {
                    out.write_double(item);
                }
            }
        }
        Amf3Value::VectorObject(vector) => {
            out.write_u8(marker::VECTOR_OBJECT);
            if let Some(index) = Amf3Value::instance_index(object_table, value) {
                out.write_u29(count_i64(index) << 1);
            } else {
                object_table.push(value.clone());
                let (fixed, type_name, values) = {
                    let borrowed = vector.borrow();
                    (
                        borrowed.is_fixed(),
                        borrowed.get_type_name().to_string(),
                        borrowed.get_values().to_vec(),
                    )
                };
                out.write_u29((count_i64(values.len()) << 1) | NO_REFERENCE_FLAG);
                out.write_u8(u8::from(fixed));
                out.write_utf8_vr(&type_name, string_table);
                for item in &values {
                    out.write_value_full(
                        item,
                        serializers,
                        string_table,
                        traits_table,
                        object_table,
                    )?;
                }
            }
        }
        Amf3Value::Dictionary(dictionary) => {
            out.write_u8(marker::DICTIONARY);
            if let Some(index) = Amf3Value::instance_index(object_table, value) {
                out.write_u29(count_i64(index) << 1);
            } else {
                object_table.push(value.clone());
                let (weak_keys, entries) = {
                    let borrowed = dictionary.borrow();
                    (borrowed.has_weak_keys(), borrowed.entries().to_vec())
                };
                out.write_u29((count_i64(entries.len()) << 1) | NO_REFERENCE_FLAG);
                out.write_u8(u8::from(weak_keys));
                for (key, member) in &entries {
                    out.write_value_full(
                        key,
                        serializers,
                        string_table,
                        traits_table,
                        object_table,
                    )?;
                    out.write_value_full(
                        member,
                        serializers,
                        string_table,
                        traits_table,
                        object_table,
                    )?;
                }
            }
        }
    }
    Ok(())
}

// The Java else-branch (`UnsupportedValueTypeException` for
// foreign classes, `Amf3OutputStream.java:469-471`) is
// unreachable for the closed Rust enum; every `Amf3Value`
// variant has a write arm above.
