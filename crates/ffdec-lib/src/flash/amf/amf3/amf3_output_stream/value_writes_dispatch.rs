// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tail write arms of `writeValue` (split for the
//! layout limit).

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::marker;
use crate::flash::amf::amf3::object_type_serialize_handler::Serializers;
use crate::flash::amf::amf3::traits::Traits;

use super::value_writes::{NO_REFERENCE_FLAG, write_byte_array};
use super::{Amf3OutputStream, Amf3WriteResult, count_i64};

/// Xml/byte-array variants of [`write_value`].
pub(super) fn write_xml_byte_array_value(
    out: &mut Amf3OutputStream,
    value: &Amf3Value,
    serializers: &Serializers,
    string_table: &mut Vec<String>,
    traits_table: &mut Vec<Traits>,
    object_table: &mut Vec<Amf3Value>,
) -> Amf3WriteResult<()> {
    match value {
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
        other => {
            write_value_vectors(
                out,
                other,
                serializers,
                string_table,
                traits_table,
                object_table,
            )?;
        }
    }
    Ok(())
}

/// Int/uint vector variants of [`write_value`].
pub(super) fn write_value_vectors(
    out: &mut Amf3OutputStream,
    value: &Amf3Value,
    serializers: &Serializers,
    string_table: &mut Vec<String>,
    traits_table: &mut Vec<Traits>,
    object_table: &mut Vec<Amf3Value>,
) -> Amf3WriteResult<()> {
    match value {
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
        other => {
            write_vector_object_dictionary_value(
                out,
                other,
                serializers,
                string_table,
                traits_table,
                object_table,
            )?;
        }
    }
    Ok(())
}

/// Double-vector/object/dictionary variants of
/// [`write_value`].
pub(super) fn write_vector_object_dictionary_value(
    out: &mut Amf3OutputStream,
    value: &Amf3Value,
    serializers: &Serializers,
    string_table: &mut Vec<String>,
    traits_table: &mut Vec<Traits>,
    object_table: &mut Vec<Amf3Value>,
) -> Amf3WriteResult<()> {
    match value {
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
        _ => {}
    }
    Ok(())
}
