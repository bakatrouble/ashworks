// SPDX-License-Identifier: LGPL-3.0-or-later
//! ECMA eval value (`flash::EcmaValue` before the module-graph
//! cycle break): the shared simplification value of the graph
//! engine, home here so `graph/` needs no `flash::` import for
//! it. Java models this as
//! `com.jpexs.decompiler.flash.ecma.EcmaPrimitive`
//! (+ `ObjectType`/`ArrayType`).

use std::rc::Rc;

use crate::graph::simple_value::SimpleValue;

/// ECMA/script value used by graph simplification
/// (`GraphTargetDialect.valToItem`, `GraphTargetItem.getResult`).
///
/// Java models this as `com.jpexs.decompiler.flash.ecma.EcmaPrimitive`
/// (+ `ObjectType`/`ArrayType`). Primitive cases plus the
/// object/array cases landed in 6e-108 (see `graph/ecma.rs`).
#[derive(Debug, Clone, PartialEq)]
pub enum EcmaValue {
    /// JavaScript `undefined`.
    Undefined,
    /// JavaScript `null`.
    Null,
    /// Boolean value.
    Bool(bool),
    /// Number value (ECMAScript double).
    Number(f64),
    /// String value.
    Str(String),
    /// ECMA object (`ObjectType`).
    Object(Rc<crate::graph::ecma::object_type::ObjectType>),
    /// ECMA array (`ArrayType`).
    Array(Rc<crate::graph::ecma::array_type::ArrayType>),
    /// Not statically computable sentinel
    /// (`NotCompileTime.INSTANCE`; unified).
    NotCompileTime(Rc<crate::graph::ecma::not_compile_time::NotCompileTime>),
    /// Decimal128 value (`macromedia.asc.util.Decimal128`).
    Decimal(crate::graph::decimal128::Decimal128),
    /// Float4 value (`Float4`).
    Float4(crate::graph::float4::Float4),
}

impl EcmaValue {
    /// ECMAScript truthiness (`EcmaPrimitive.toBoolean` semantics).
    #[must_use]
    pub fn to_boolean(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Bool(b) => *b,
            Self::Number(n) => *n != 0.0 && !n.is_nan(),
            Self::Str(s) => !s.is_empty(),
            // Java EcmaScript.toBoolean falls through to
            // `return true` for NotCompileTime/Decimal128/
            // Float4 (other Object).
            Self::Object(_)
            | Self::Array(_)
            | Self::NotCompileTime(_)
            | Self::Decimal(_)
            | Self::Float4(_) => true,
        }
    }

    /// ECMAScript number conversion (`EcmaPrimitive.toNumber` semantics
    /// for the primitive cases).
    #[must_use]
    pub fn to_number(&self) -> f64 {
        match self {
            // NotCompileTime/Decimal128: Java toPrimitive
            // else-branch -> Undefined -> NaN. Float4: the
            // explicit EcmaScript.toNumber Float4 arm -> NaN.
            Self::Undefined | Self::NotCompileTime(_) | Self::Decimal(_) | Self::Float4(_) => {
                f64::NAN
            }
            Self::Bool(true) => 1.0,
            Self::Null | Self::Bool(false) => 0.0,
            Self::Number(n) => *n,
            // Java Double.valueOf grammar (EcmaScript.toNumber
            // string arm, EcmaScript.java:74-84; empty -> 0).
            Self::Str(s) => {
                if s.is_empty() {
                    0.0
                } else {
                    crate::graph::ecma::ecma_script::java_parse_double(s)
                }
            }
            // Java ObjectType.valueOf/ArrayType: toNumber(toString()).
            Self::Object(object) => Self::Str(object.display_string().to_string()).to_number(),
            Self::Array(array) => Self::Str(array.display_string()).to_number(),
        }
    }

    /// ECMAScript ToInt32 (`EcmaScript.toInt32` =
    /// `(int) toUint32` with Java `(long)` saturation;
    /// delegated to the `ecma_script` port, —
    /// the previous modulo-2^32 form diverged for
    /// |value| >= 2^63).
    #[must_use]
    pub fn to_int32(&self) -> i32 {
        crate::graph::ecma::ecma_script::to_int32(self)
    }

    /// ECMAScript string conversion (`EcmaPrimitive.toString` semantics
    /// for the primitive cases).
    #[must_use]
    pub fn to_string_value(&self) -> String {
        match self {
            Self::Undefined => "undefined".to_string(),
            Self::Null => "null".to_string(),
            Self::Bool(true) => "true".to_string(),
            Self::Bool(false) => "false".to_string(),
            Self::Number(n) => crate::graph::ecma::number_to_string(*n),
            Self::Str(s) => s.clone(),
            Self::Object(object) => object.display_string().to_string(),
            Self::Array(array) => array.display_string(),
            // Java NotCompileTime.toString().
            Self::NotCompileTime(_) => "not_compile_time".to_string(),
            Self::Decimal(decimal) => decimal.to_string(),
            // Java Float4 has no toString override (default
            // Object identity string upstream); the port
            // renders the components (documented deviation).
            Self::Float4(float4) => format!(
                "float4({},{},{},{})",
                crate::graph::ecma::number_to_string(f64::from(float4.values[0])),
                crate::graph::ecma::number_to_string(f64::from(float4.values[1])),
                crate::graph::ecma::number_to_string(f64::from(float4.values[2])),
                crate::graph::ecma::number_to_string(f64::from(float4.values[3]))
            ),
        }
    }
}

impl SimpleValue for EcmaValue {
    fn is_simple_value(&self) -> bool {
        // Java ObjectType/ArrayType values are not simple
        // values; the primitive cases are.
        !matches!(
            self,
            Self::Object(_)
                | Self::Array(_)
                | Self::NotCompileTime(_)
                | Self::Decimal(_)
                | Self::Float4(_)
        )
    }
}
