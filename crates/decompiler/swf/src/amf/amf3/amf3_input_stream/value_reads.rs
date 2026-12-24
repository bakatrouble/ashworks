// SPDX-License-Identifier: LGPL-3.0-or-later
//! `readValue` dispatch of the port of
//! `com.jpexs.decompiler.flash.amf.amf3.Amf3InputStream`
//! (Java `Amf3InputStream.java:442-1002`; DumpInfo/logging
//! calls dropped, see `amf3_input_stream/mod.rs`).
//!
//! Faithful quirks preserved:
//! - sealed-member `NoSerializerExistsException`s are caught,
//!   padded with `UNKNOWN`, and swallowed — the Java `error`
//!   local (`Amf3InputStream.java:685-696`) is never rethrown;
//! - dictionary padding re-`put`s the `UNKNOWN` singleton,
//!   collapsing to one entry under identity semantics.

use std::cell::RefCell;
use std::rc::Rc;

use crate::amf::amf3::Amf3Value;
use crate::amf::amf3::marker;
use crate::amf::amf3::no_serializer_exists_exception::NoSerializerExistsException;
use crate::amf::amf3::object_type_serialize_handler::Serializers;
use crate::amf::amf3::traits::Traits;
use crate::amf::amf3::types::basic_type::BasicType;
use crate::amf::amf3::types::byte_array_type::ByteArrayType;
use crate::amf::amf3::types::date_type::DateType;
use crate::amf::amf3::types::vector_double_type::VectorDoubleType;
use crate::amf::amf3::types::vector_int_type::VectorIntType;
use crate::amf::amf3::types::vector_uint_type::VectorUIntType;
use crate::amf::amf3::types::xml_doc_type::XmlDocType;
use crate::amf::amf3::types::xml_type::XmlType;
use crate::amf::amf3::unsupported_value_type_exception::UnsupportedValueTypeException;

use super::{Amf3InputStream, Amf3ReadError, Amf3ReadResult};

pub(crate) fn rethrow_no_serializer(error: &Amf3ReadError, incomplete: Amf3Value) -> Amf3ReadError {
    match error.as_no_serializer() {
        Some(inner) => Amf3ReadError::no_serializer(NoSerializerExistsException::new(
            inner.get_class_name(),
            Some(incomplete),
        )),
        None => error.clone(),
    }
}

pub(crate) fn object_ref(object_table: &[Amf3Value], u29: i64) -> Amf3ReadResult<Amf3Value> {
    let index = usize::try_from(u29 >> 1).unwrap_or(usize::MAX);
    object_table.get(index).cloned().ok_or_else(|| {
        Amf3ReadError::from(crate::end_of_stream_exception::EndOfStreamException::new())
    })
}

/// Reads one AMF3 value (Java `readValue` body).
pub fn read_value(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
) -> Amf3ReadResult<Amf3Value> {
    let marker_byte = input.read_u8()?;
    match marker_byte {
        marker::UNDEFINED => Ok(Amf3Value::Basic(BasicType::Undefined)),
        marker::NULL => Ok(Amf3Value::Basic(BasicType::Null)),
        marker::FALSE => Ok(Amf3Value::Bool(false)),
        marker::TRUE => Ok(Amf3Value::Bool(true)),
        marker::INTEGER => Ok(Amf3Value::Int(input.read_s29()?)),
        marker::DOUBLE => Ok(Amf3Value::Double(input.read_double()?)),
        marker::STRING => Ok(Amf3Value::Str(input.read_utf8_vr(string_table)?)),
        marker::XML_DOC => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let text = input.read_utf8_char(u >> 1)?;
                let ret = Amf3Value::XmlDoc(Rc::new(RefCell::new(XmlDocType::new(text))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        marker::DATE => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let value = input.read_double()?;
                let ret = Amf3Value::Date(Rc::new(RefCell::new(DateType::new(value))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        other => read_array_object_value(
            input,
            serializers,
            object_table,
            traits_table,
            string_table,
            other,
        ),
    }
}

/// Array/object markers of [`read_value`].
fn read_array_object_value(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
    marker_byte: u8,
) -> Amf3ReadResult<Amf3Value> {
    match marker_byte {
        marker::ARRAY => super::container_reads::read_array(
            input,
            serializers,
            object_table,
            traits_table,
            string_table,
        ),
        marker::OBJECT => super::container_reads::read_object(
            input,
            serializers,
            object_table,
            traits_table,
            string_table,
        ),
        marker::XML => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let text = input.read_utf8_char(u >> 1)?;
                let ret = Amf3Value::Xml(Rc::new(RefCell::new(XmlType::new(text))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        marker::BYTE_ARRAY => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let length = usize::try_from(u >> 1).unwrap_or(0);
                let bytes = input.read_bytes(length)?;
                let ret = Amf3Value::ByteArray(Rc::new(RefCell::new(ByteArrayType::new(bytes))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        other => read_vector_value(
            input,
            serializers,
            object_table,
            traits_table,
            string_table,
            other,
        ),
    }
}

/// Vector markers of [`read_value`].
fn read_vector_value(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
    marker_byte: u8,
) -> Amf3ReadResult<Amf3Value> {
    match marker_byte {
        marker::VECTOR_INT => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let count = usize::try_from(u >> 1).unwrap_or(0);
                let fixed = input.read_u8()? == 1;
                let mut values: Vec<i64> = Vec::with_capacity(count.min(input.available()));
                for _ in 0..count {
                    values.push(input.read_s32()?);
                }
                let ret =
                    Amf3Value::VectorInt(Rc::new(RefCell::new(VectorIntType::new(fixed, values))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        marker::VECTOR_UINT => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let count = usize::try_from(u >> 1).unwrap_or(0);
                let fixed = input.read_u8()? == 1;
                let mut values: Vec<i64> = Vec::with_capacity(count.min(input.available()));
                for _ in 0..count {
                    values.push(input.read_u32()?);
                }
                let ret = Amf3Value::VectorUInt(Rc::new(RefCell::new(VectorUIntType::new(
                    fixed, values,
                ))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        marker::VECTOR_DOUBLE => {
            let u = input.read_u29()?;
            if (u & 1) == 1 {
                let count = usize::try_from(u >> 1).unwrap_or(0);
                let fixed = input.read_u8()? == 1;
                let mut values: Vec<f64> = Vec::with_capacity(count.min(input.available()));
                for _ in 0..count {
                    values.push(input.read_double()?);
                }
                let ret = Amf3Value::VectorDouble(Rc::new(RefCell::new(VectorDoubleType::new(
                    fixed, values,
                ))));
                object_table.push(ret.clone());
                Ok(ret)
            } else {
                object_ref(object_table, u)
            }
        }
        marker::VECTOR_OBJECT => super::container_reads::read_vector_object(
            input,
            serializers,
            object_table,
            traits_table,
            string_table,
        ),
        marker::DICTIONARY => super::container_reads::read_dictionary(
            input,
            serializers,
            object_table,
            traits_table,
            string_table,
        ),
        other => Err(Amf3ReadError::from(
            UnsupportedValueTypeException::from_marker(i32::from(other)),
        )),
    }
}
