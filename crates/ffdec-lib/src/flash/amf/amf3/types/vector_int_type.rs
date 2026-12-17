// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.VectorIntType`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;
use super::abstract_vector_type::AbstractVectorType;

/// AMF3 vector of int type (Java `VectorIntType extends
/// AbstractVectorType<Long>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VectorIntType {
    base: AbstractVectorType<i64>,
}

impl VectorIntType {
    /// Constructs (Java `VectorIntType(boolean, List<Long>)`).
    #[must_use]
    pub fn new(fixed: bool, values: Vec<i64>) -> Self {
        Self {
            base: AbstractVectorType::new(fixed, values),
        }
    }

    /// Base vector data.
    #[must_use]
    pub const fn base(&self) -> &AbstractVectorType<i64> {
        &self.base
    }

    /// Whether fixed-size (Java `isFixed`).
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.base.is_fixed()
    }

    /// Values (Java `getValues`).
    #[must_use]
    pub fn get_values(&self) -> &[i64] {
        self.base.get_values()
    }

    /// Type name (Java `getTypeName` returns `"int"`).
    #[must_use]
    pub fn get_type_name(&self) -> &'static str {
        "int"
    }
}

impl WithSubValues for VectorIntType {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        self.base.get_sub_values()
    }
}

impl Amf3ValueType for VectorIntType {}

impl fmt::Display for VectorIntType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::VectorInt(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
