// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.Amf3Value`
//! (text-held AMF3 value used as a tag field).
//!
//! Java stores the exported text form and re-parses it on
//! `getValue`; the port keeps that contract (export via
//! `Amf3Exporter` with `"  "`/`"\n"`, parse via
//! `Amf3Importer`, unknown on parse failure).

use super::Amf3Value as Amf3EnumValue;
use crate::flash::exporters::amf::amf3::amf_to_string_with;
use crate::flash::importers::amf::amf3::{ImportedValue, string_to_amf};

/// Text-held AMF3 value (Java class `Amf3Value`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Amf3Value {
    data: String,
}

impl Amf3Value {
    /// Empty value (Java no-arg constructor → `setValue(null)`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            data: String::new(),
        }
    }

    /// Constructs from a value (Java `(Object)` constructor;
    /// `None` mirrors Java `null` → empty text).
    pub fn with_value(value: Option<&Amf3EnumValue>) -> Result<Self, String> {
        let mut ret = Self::new();
        ret.set_value(value)?;
        Ok(ret)
    }

    /// Stored text (Java `data` field via `toString`).
    #[must_use]
    pub fn data(&self) -> &str {
        &self.data
    }

    /// Replaces stored text (SWF field framework surface).
    pub fn set_data(&mut self, data: String) {
        self.data = data;
    }

    /// Sets the value (Java `setValue`): validates the Java
    /// type set (`Long`/`Double`/`String`/`Boolean`/
    /// `Amf3ValueType`), then exports with `"  "` indent and
    /// `"\n"` newlines. `ByteArrayType` is invalid in Java
    /// (it does not implement `Amf3ValueType`).
    pub fn set_value(&mut self, value: Option<&Amf3EnumValue>) -> Result<(), String> {
        if !Self::is_value_valid(value) {
            let name = value.map_or("null", simple_class_name);
            return Err(format!("Invalid Amf value: {name}"));
        }
        self.data = match value {
            None => String::new(),
            Some(amf_value) => amf_to_string_with(amf_value, "  ", "\n"),
        };
        Ok(())
    }

    /// Whether the value is a legal AMF3 value (Java
    /// `isValueValid`).
    #[must_use]
    pub fn is_value_valid(value: Option<&Amf3EnumValue>) -> bool {
        !matches!(value, Some(Amf3EnumValue::ByteArray(_)))
    }

    /// Parsed value (Java `getValue`): parse failures yield
    /// `BasicType.UNKNOWN`.
    #[must_use]
    pub fn get_value(&self) -> ImportedValue {
        match string_to_amf(&self.data) {
            Ok(imported) => imported,
            Err(_) => ImportedValue::Amf(Amf3EnumValue::unknown()),
        }
    }
}

fn simple_class_name(value: &Amf3EnumValue) -> &'static str {
    match value {
        Amf3EnumValue::Basic(_) => "BasicType",
        Amf3EnumValue::Bool(_) => "Boolean",
        Amf3EnumValue::Int(_) => "Long",
        Amf3EnumValue::Double(_) => "Double",
        Amf3EnumValue::Str(_) => "String",
        Amf3EnumValue::XmlDoc(_) => "XmlDocType",
        Amf3EnumValue::Date(_) => "DateType",
        Amf3EnumValue::Array(_) => "ArrayType",
        Amf3EnumValue::Object(_) => "ObjectType",
        Amf3EnumValue::Xml(_) => "XmlType",
        Amf3EnumValue::ByteArray(_) => "ByteArrayType",
        Amf3EnumValue::VectorInt(_) => "VectorIntType",
        Amf3EnumValue::VectorUInt(_) => "VectorUIntType",
        Amf3EnumValue::VectorDouble(_) => "VectorDoubleType",
        Amf3EnumValue::VectorObject(_) => "VectorObjectType",
        Amf3EnumValue::Dictionary(_) => "DictionaryType",
    }
}

impl std::fmt::Display for Amf3Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.data)
    }
}
