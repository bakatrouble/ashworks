// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.VectorObjectType`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;
use super::abstract_vector_type::AbstractVectorType;

/// AMF3 vector of objects type (Java `VectorObjectType extends
/// AbstractVectorType<Object>`).
#[derive(Debug, Clone, PartialEq)]
pub struct VectorObjectType {
    base: AbstractVectorType<Amf3Value>,
    type_name: String,
}

impl VectorObjectType {
    /// Constructs (Java `VectorObjectType(boolean, String, List)`).
    #[must_use]
    pub fn new(fixed: bool, type_name: String, values: Vec<Amf3Value>) -> Self {
        Self {
            base: AbstractVectorType::new(fixed, values),
            type_name,
        }
    }

    /// Base vector data.
    #[must_use]
    pub const fn base(&self) -> &AbstractVectorType<Amf3Value> {
        &self.base
    }

    /// Whether fixed-size (Java `isFixed`).
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.base.is_fixed()
    }

    /// Values (Java `getValues`).
    #[must_use]
    pub fn get_values(&self) -> &[Amf3Value] {
        self.base.get_values()
    }

    /// Element type name (Java `getTypeName`; `"*"` for any type).
    #[must_use]
    pub fn get_type_name(&self) -> &str {
        &self.type_name
    }

    /// Replaces values (Java `getValues().set(i, …)` mutation
    /// surface used by the AMF importer).
    pub fn set_values(&mut self, values: Vec<Amf3Value>) {
        *self.base.get_values_mut() = values;
    }
}

impl WithSubValues for VectorObjectType {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        self.get_values().to_vec()
    }
}

impl Amf3ValueType for VectorObjectType {}

impl fmt::Display for VectorObjectType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::VectorObject(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
