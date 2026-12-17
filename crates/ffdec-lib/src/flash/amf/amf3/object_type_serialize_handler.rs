// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.ObjectTypeSerializeHandler`
//! (interface for serialization of a given externalized type).
//!
//! Deviation: Java handlers read/write raw streams directly;
//! the port passes the AMF3 streams (whose raw byte methods
//! mirror the Java `InputStream`/`OutputStream` surface) and
//! a plain byte buffer on the write side.

use std::collections::HashMap;
use std::rc::Rc;

use super::Amf3Value;
use super::amf3_input_stream::{Amf3InputStream, Amf3ReadResult};
use super::amf3_output_stream::Amf3WriteResult;
use super::list_map::ListMap;

/// Interface for serialization objects of a given type
/// (Java `ObjectTypeSerializeHandler`).
pub trait ObjectTypeSerializeHandler {
    /// Reads an object from the input stream (Java
    /// `readObject`); the stream position after the call
    /// delimits the serialized payload.
    fn read_object(
        &self,
        class_name: &str,
        input: &mut Amf3InputStream<'_>,
    ) -> Amf3ReadResult<ListMap<String, Amf3Value>>;

    /// Writes an object to the output buffer (Java
    /// `writeObject`).
    fn write_object(
        &self,
        members: &ListMap<String, Amf3Value>,
        out: &mut Vec<u8>,
    ) -> Amf3WriteResult<()>;
}

/// Serializer registry keyed by class name (Java
/// `Map<String, ObjectTypeSerializeHandler>`).
pub type Serializers = HashMap<String, Rc<dyn ObjectTypeSerializeHandler>>;
