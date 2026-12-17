// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.VectorDoubleType`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;
use super::abstract_vector_type::AbstractVectorType;

/// AMF3 vector of double type (Java `VectorDoubleType extends
/// AbstractVectorType<Double>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VectorDoubleType {
    base: AbstractVectorType<f64>,
}

impl VectorDoubleType {
    /// Constructs (Java `VectorDoubleType(boolean, List<Double>)`).
    #[must_use]
    pub fn new(fixed: bool, values: Vec<f64>) -> Self {
        Self {
            base: AbstractVectorType::new(fixed, values),
        }
    }

    /// Base vector data.
    #[must_use]
    pub const fn base(&self) -> &AbstractVectorType<f64> {
        &self.base
    }

    /// Whether fixed-size (Java `isFixed`).
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        self.base.is_fixed()
    }

    /// Values (Java `getValues`).
    #[must_use]
    pub fn get_values(&self) -> &[f64] {
        self.base.get_values()
    }

    /// Type name (Java `getTypeName` returns `"Number"`).
    #[must_use]
    pub fn get_type_name(&self) -> &'static str {
        "Number"
    }
}

impl WithSubValues for VectorDoubleType {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        self.base.get_sub_values()
    }
}

impl Amf3ValueType for VectorDoubleType {}

impl fmt::Display for VectorDoubleType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::VectorDouble(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
