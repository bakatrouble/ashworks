// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash` — only the decompiler pipeline
//! classes needed for ABC->source (see the file map in
//! `docs/workflow/ffdec-lib-port.md`). The SWF container port is
//! landing slice by slice (header + byte reader foundation in
//! `swf_header`/`swf_input_stream`); full tag parsing pending.

use std::rc::Rc;

pub mod abc;
pub mod action;
pub mod amf;
pub mod app_resources;
pub mod base_local_data;
pub mod configuration;
pub mod deobfuscation_listener;
pub mod ecma;
pub mod end_of_stream_exception;
pub mod exporters;
pub mod final_process_local_data;
pub mod harman;
pub mod helpers;
pub mod identifiers_deobfuscation;
pub mod importers;
pub mod math;
pub mod packers;
pub mod parse_exception;
pub mod search;
pub mod source_generator_local_data;
pub mod swf;
pub mod swf_compression;
pub mod swf_header;
pub mod swf_input_stream;
pub mod swf_open_exception;
pub mod swf_output_stream;
pub mod tags;
pub mod timeline;
pub mod types;
pub mod value_too_large_exception;
pub mod xfl;

use std::collections::HashSet;

use crate::graph::simple_value::SimpleValue;

/// ECMA/script value used by graph simplification
/// (`GraphTargetDialect.valToItem`, `GraphTargetItem.getResult`).
///
/// Java models this as `com.jpexs.decompiler.flash.ecma.EcmaPrimitive`
/// (+ `ObjectType`/`ArrayType`). Primitive cases plus the
/// object/array cases landed in 6e-108 (see `flash/ecma.rs`).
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
    Object(Rc<crate::flash::ecma::object_type::ObjectType>),
    /// ECMA array (`ArrayType`).
    Array(Rc<crate::flash::ecma::array_type::ArrayType>),
    /// Not statically computable sentinel
    /// (`NotCompileTime.INSTANCE`; unified FLEX-229).
    NotCompileTime(Rc<crate::flash::ecma::not_compile_time::NotCompileTime>),
    /// Decimal128 value (`macromedia.asc.util.Decimal128`;
    /// FLEX-229 slice 3a).
    Decimal(crate::flash::abc::types::decimal128::Decimal128),
    /// Float4 value (`Float4`; FLEX-229 slice 3a).
    Float4(crate::flash::abc::types::float4::Float4),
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
                    crate::flash::ecma::ecma_script::java_parse_double(s)
                }
            }
            // Java ObjectType.valueOf/ArrayType: toNumber(toString()).
            Self::Object(object) => Self::Str(object.display_string().to_string()).to_number(),
            Self::Array(array) => Self::Str(array.display_string()).to_number(),
        }
    }

    /// ECMAScript ToInt32 (`EcmaScript.toInt32` =
    /// `(int) toUint32` with Java `(long)` saturation;
    /// delegated to the `ecma_script` port, FLEX-229 —
    /// the previous modulo-2^32 form diverged for
    /// |value| >= 2^63).
    #[must_use]
    pub fn to_int32(&self) -> i32 {
        crate::flash::ecma::ecma_script::to_int32(self)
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
            Self::Number(n) => crate::flash::ecma::number_to_string(*n),
            Self::Str(s) => s.clone(),
            Self::Object(object) => object.display_string().to_string(),
            Self::Array(array) => array.display_string(),
            // Java NotCompileTime.toString().
            Self::NotCompileTime(_) => "not_compile_time".to_string(),
            Self::Decimal(decimal) => decimal.to_string(),
            // Java Float4 has no toString override (default
            // Object identity string upstream); the port
            // renders the components (documented deviation,
            // FLEX-229 slice 3a).
            Self::Float4(float4) => format!(
                "float4({},{},{},{})",
                crate::flash::ecma::number_to_string(f64::from(float4.values[0])),
                crate::flash::ecma::number_to_string(f64::from(float4.values[1])),
                crate::flash::ecma::number_to_string(f64::from(float4.values[2])),
                crate::flash::ecma::number_to_string(f64::from(float4.values[3]))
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

/// The set of used deobfuscations (`Set<String> usedDeobfuscations`).
pub type UsedDeobfuscations = HashSet<String>;
