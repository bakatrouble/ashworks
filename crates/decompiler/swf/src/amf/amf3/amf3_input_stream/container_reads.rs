// SPDX-License-Identifier: LGPL-3.0-or-later
//! Container branches (array/object/vector-object/dictionary)
//! of the `readValue` dispatch; split from `value_reads` for
//! the 400-line layout limit. Behavior per
//! `Amf3InputStream.java` (see `value_reads` module doc).

use std::cell::RefCell;
use std::rc::Rc;

use crate::amf::amf3::Amf3Value;
use crate::amf::amf3::list_map::ListMap;
use crate::amf::amf3::no_serializer_exists_exception::NoSerializerExistsException;
use crate::amf::amf3::object_type_serialize_handler::Serializers;
use crate::amf::amf3::traits::Traits;
use crate::amf::amf3::types::array_type::ArrayType;
use crate::amf::amf3::types::dictionary_type::DictionaryType;
use crate::amf::amf3::types::object_type::ObjectType;
use crate::amf::amf3::types::vector_object_type::VectorObjectType;

use super::value_reads::{object_ref, rethrow_no_serializer};
use super::{Amf3InputStream, Amf3ReadError, Amf3ReadResult};

pub(crate) fn read_array(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
) -> Amf3ReadResult<Amf3Value> {
    let u = input.read_u29()?;
    if (u & 1) != 1 {
        return object_ref(object_table, u);
    }
    let dense_count = usize::try_from(u >> 1).unwrap_or(0);
    let ret_array = Rc::new(RefCell::new(ArrayType::new(Vec::new(), ListMap::new())));
    let ret_value = Amf3Value::Array(ret_array.clone());
    object_table.push(ret_value.clone());

    let mut assoc_part: ListMap<String, Amf3Value> = ListMap::new();
    loop {
        let key = input.read_utf8_vr(string_table)?;
        if key.is_empty() {
            break;
        }
        match input.read_value_full(serializers, object_table, traits_table, string_table) {
            Ok(value) => {
                assoc_part.put(key, value);
            }
            Err(error) => {
                if error.as_no_serializer().is_some() {
                    let incomplete = error
                        .as_no_serializer()
                        .and_then(|e| e.get_incomplete_data().clone());
                    assoc_part.put(key, incomplete.unwrap_or_else(Amf3Value::unknown));
                    ret_array.borrow_mut().set_associative_values(assoc_part);
                    return Err(rethrow_no_serializer(&error, ret_value));
                }
                return Err(error);
            }
        }
    }
    ret_array.borrow_mut().set_associative_values(assoc_part);

    let mut dense_part: Vec<Amf3Value> = Vec::new();
    for i in 0..dense_count {
        match input.read_value_full(serializers, object_table, traits_table, string_table) {
            Ok(value) => dense_part.push(value),
            Err(error) => {
                if error.as_no_serializer().is_some() {
                    let incomplete = error
                        .as_no_serializer()
                        .and_then(|e| e.get_incomplete_data().clone());
                    dense_part.push(incomplete.unwrap_or_else(Amf3Value::unknown));
                    for _ in (i + 1)..dense_count {
                        dense_part.push(Amf3Value::unknown());
                    }
                    ret_array.borrow_mut().set_dense_values(dense_part);
                    return Err(rethrow_no_serializer(&error, ret_value));
                }
                return Err(error);
            }
        }
    }
    ret_array.borrow_mut().set_dense_values(dense_part);
    Ok(ret_value)
}

pub(crate) fn read_object(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
) -> Amf3ReadResult<Amf3Value> {
    let u = input.read_u29()?;
    if (u & 1) != 1 {
        return object_ref(object_table, u);
    }
    let traits: Traits = if ((u >> 1) & 1) == 1 {
        if ((u >> 2) & 1) == 1 {
            return read_externalized_object(input, serializers, object_table, string_table);
        }
        let dynamic = ((u >> 3) & 1) == 1;
        let num_sealed = usize::try_from(u >> 4).unwrap_or(0);
        let class_name = input.read_utf8_vr(string_table)?;
        let mut sealed_names: Vec<String> = Vec::new();
        for _ in 0..num_sealed {
            sealed_names.push(input.read_utf8_vr(string_table)?);
        }
        let traits = Traits::new(&class_name, dynamic, sealed_names);
        traits_table.push(traits.clone());
        traits
    } else {
        let index = usize::try_from(u >> 2).unwrap_or(usize::MAX);
        traits_table.get(index).cloned().ok_or_else(|| {
            Amf3ReadError::from(crate::end_of_stream_exception::EndOfStreamException::new())
        })?
    };

    let ret_object = Rc::new(RefCell::new(ObjectType::new(traits.clone())));
    let ret_value = Amf3Value::Object(ret_object.clone());
    object_table.push(ret_value.clone());

    let sealed_names = traits.get_sealed_member_names();
    let mut sealed_values: Vec<Amf3Value> = Vec::new();
    for i in 0..sealed_names.len() {
        match input.read_value_full(serializers, object_table, traits_table, string_table) {
            Ok(value) => sealed_values.push(value),
            Err(error) => {
                if error.as_no_serializer().is_some() {
                    let incomplete = error
                        .as_no_serializer()
                        .and_then(|e| e.get_incomplete_data().clone());
                    sealed_values.push(incomplete.unwrap_or_else(Amf3Value::unknown));
                    for _ in (i + 1)..sealed_names.len() {
                        sealed_values.push(Amf3Value::unknown());
                    }
                    // Java `error` local is never rethrown here
                    // (Amf3InputStream.java:685-750).
                    break;
                }
                return Err(error);
            }
        }
    }
    let mut sealed_members: ListMap<String, Amf3Value> = ListMap::new();
    for (name, value) in sealed_names.iter().zip(sealed_values) {
        sealed_members.put(name.clone(), value);
    }
    ret_object.borrow_mut().set_sealed_members(sealed_members);

    if traits.is_dynamic() {
        let mut dynamic_members: ListMap<String, Amf3Value> = ListMap::new();
        loop {
            let member_name = input.read_utf8_vr(string_table)?;
            if member_name.is_empty() {
                break;
            }
            match input.read_value_full(serializers, object_table, traits_table, string_table) {
                Ok(value) => {
                    dynamic_members.put(member_name, value);
                }
                Err(error) => {
                    if error.as_no_serializer().is_some() {
                        let incomplete = error
                            .as_no_serializer()
                            .and_then(|e| e.get_incomplete_data().clone());
                        dynamic_members
                            .put(member_name, incomplete.unwrap_or_else(Amf3Value::unknown));
                        ret_object.borrow_mut().set_dynamic_members(dynamic_members);
                        return Err(rethrow_no_serializer(&error, ret_value));
                    }
                    return Err(error);
                }
            }
        }
        ret_object.borrow_mut().set_dynamic_members(dynamic_members);
    }
    Ok(ret_value)
}

/// Externalized-object branch of [`read_object`]
/// (Java `readObject` with the externalized bit set).
fn read_externalized_object(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    string_table: &mut Vec<String>,
) -> Amf3ReadResult<Amf3Value> {
    let class_name = input.read_utf8_vr(string_table)?;
    let Some(handler) = serializers.get(&class_name) else {
        let incomplete = ObjectType::new_serialized(
            Traits::new(&class_name, false, Vec::new()),
            None,
            ListMap::new(),
        );
        return Err(Amf3ReadError::no_serializer(
            NoSerializerExistsException::new(
                &class_name,
                Some(Amf3Value::Object(Rc::new(RefCell::new(incomplete)))),
            ),
        ));
    };
    let start_pos = input.get_pos();
    let members = handler.read_object(&class_name, input)?;
    let end_pos = input.get_pos();
    let serialized_data = input.read_bytes_range(start_pos, end_pos);
    let ret = Amf3Value::Object(Rc::new(RefCell::new(ObjectType::new_serialized(
        Traits::new(&class_name, false, Vec::new()),
        Some(serialized_data),
        members,
    ))));
    object_table.push(ret.clone());
    Ok(ret)
}

pub(crate) fn read_vector_object(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
) -> Amf3ReadResult<Amf3Value> {
    let u = input.read_u29()?;
    if (u & 1) != 1 {
        return object_ref(object_table, u);
    }
    let count = usize::try_from(u >> 1).unwrap_or(0);
    let fixed = input.read_u8()? == 1;
    let type_name = input.read_utf8_vr(string_table)?;
    let mut values: Vec<Amf3Value> = Vec::new();
    let mut pending_error: Option<Amf3ReadError> = None;
    for i in 0..count {
        match input.read_value_full(serializers, object_table, traits_table, string_table) {
            Ok(value) => values.push(value),
            Err(error) => {
                if error.as_no_serializer().is_some() {
                    let incomplete = error
                        .as_no_serializer()
                        .and_then(|e| e.get_incomplete_data().clone());
                    values.push(incomplete.unwrap_or_else(Amf3Value::unknown));
                    for _ in (i + 1)..count {
                        values.push(Amf3Value::unknown());
                    }
                    pending_error = Some(error);
                    break;
                }
                return Err(error);
            }
        }
    }
    let ret = Amf3Value::VectorObject(Rc::new(RefCell::new(VectorObjectType::new(
        fixed, type_name, values,
    ))));
    object_table.push(ret.clone());
    if let Some(error) = pending_error {
        return Err(rethrow_no_serializer(&error, ret));
    }
    Ok(ret)
}

pub(crate) fn read_dictionary(
    input: &mut Amf3InputStream<'_>,
    serializers: &Serializers,
    object_table: &mut Vec<Amf3Value>,
    traits_table: &mut Vec<Traits>,
    string_table: &mut Vec<String>,
) -> Amf3ReadResult<Amf3Value> {
    let u = input.read_u29()?;
    if (u & 1) != 1 {
        return object_ref(object_table, u);
    }
    let num_entries = usize::try_from(u >> 1).unwrap_or(0);
    let weak_keys = input.read_u8()? == 1;
    let ret_dict = Rc::new(RefCell::new(DictionaryType::new(weak_keys)));
    let ret_value = Amf3Value::Dictionary(ret_dict.clone());
    object_table.push(ret_value.clone());

    let mut pending_error: Option<Amf3ReadError> = None;
    for i in 0..num_entries {
        let (key, value) =
            match input.read_value_full(serializers, object_table, traits_table, string_table) {
                Ok(key) => match input.read_value_full(
                    serializers,
                    object_table,
                    traits_table,
                    string_table,
                ) {
                    Ok(value) => (key, value),
                    Err(error) => {
                        if error.as_no_serializer().is_some() {
                            pending_error = Some(error);
                            (key, Amf3Value::unknown())
                        } else {
                            return Err(error);
                        }
                    }
                },
                Err(error) => {
                    if error.as_no_serializer().is_some() {
                        pending_error = Some(error);
                        (Amf3Value::unknown(), Amf3Value::unknown())
                    } else {
                        return Err(error);
                    }
                }
            };
        ret_dict.borrow_mut().put(key, value);
        if let Some(error) = pending_error.take() {
            for _ in (i + 1)..num_entries {
                ret_dict
                    .borrow_mut()
                    .put(Amf3Value::unknown(), Amf3Value::unknown());
            }
            return Err(rethrow_no_serializer(&error, ret_value));
        }
    }
    Ok(ret_value)
}
