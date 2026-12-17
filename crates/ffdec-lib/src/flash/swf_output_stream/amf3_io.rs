// SPDX-License-Identifier: LGPL-3.0-or-later
//! AMF3 write seam of the port of
//! `com.jpexs.decompiler.flash.SWFOutputStream`
//! (`writeAmf3Object`, `SWFOutputStream.java:2228-2243`).

use crate::flash::amf::amf3::amf3_output_stream::{Amf3OutputStream, Amf3WriteError};
use crate::flash::amf::amf3::amf3_value::Amf3Value;
use crate::flash::amf::amf3::object_type_serialize_handler::Serializers;
use crate::flash::amf::amf3::unsupported_value_type_exception::UnsupportedValueTypeException;
use crate::flash::importers::amf::amf3::ImportedValue;

use super::SwfOutputStream;

impl SwfOutputStream {
    /// Writes an AMF3 value (Java `writeAmf3Object(Amf3Value)`).
    pub fn write_amf3_object(&mut self, value: &Amf3Value) -> Result<(), Amf3WriteError> {
        self.write_amf3_object_with_serializers(value, &Serializers::new())
    }

    /// Writes an AMF3 value with serializers (Java
    /// `writeAmf3Object(Amf3Value, Map)`): the text value is
    /// parsed (`getValue`) and re-encoded. Raw imported
    /// trees (Java `JsObject`/`JsArray`) hit the writer's
    /// unsupported-type branch, as in Java.
    pub fn write_amf3_object_with_serializers(
        &mut self,
        value: &Amf3Value,
        serializers: &Serializers,
    ) -> Result<(), Amf3WriteError> {
        match value.get_value() {
            ImportedValue::Amf(amf_value) => {
                let mut amf_output = Amf3OutputStream::new();
                amf_output.write_value_with_serializers(&amf_value, serializers)?;
                let bytes = amf_output.into_bytes();
                self.write_bytes(&bytes);
                Ok(())
            }
            ImportedValue::Raw(_) => Err(Amf3WriteError::from(
                UnsupportedValueTypeException::from_class("JsObject"),
            )),
        }
    }
}
