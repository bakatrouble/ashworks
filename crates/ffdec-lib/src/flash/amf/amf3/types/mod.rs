// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.amf.amf3.types`
//! (AMF3 value type classes; see the file map in
//! `docs/workflow/ffdec-lib-port.md`).

pub mod abstract_vector_type;
pub mod array_type;
pub mod basic_type;
pub mod byte_array_type;
pub mod date_type;
pub mod dictionary_type;
pub mod object_type;
pub mod vector_double_type;
pub mod vector_int_type;
pub mod vector_object_type;
pub mod vector_uint_type;
pub mod xml_doc_type;
pub mod xml_type;

/// Interface for AMF3 value types (Java `Amf3ValueType`).
pub trait Amf3ValueType {}
