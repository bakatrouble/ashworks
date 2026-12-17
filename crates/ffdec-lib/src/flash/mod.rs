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
            Self::Object(_) | Self::Array(_) => true,
        }
    }

    /// ECMAScript number conversion (`EcmaPrimitive.toNumber` semantics
    /// for the primitive cases).
    #[must_use]
    pub fn to_number(&self) -> f64 {
        match self {
            Self::Undefined => f64::NAN,
            Self::Bool(true) => 1.0,
            Self::Null | Self::Bool(false) => 0.0,
            Self::Number(n) => *n,
            Self::Str(s) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
            // Java ObjectType.valueOf/ArrayType: toNumber(toString()).
            Self::Object(object) => Self::Str(object.display_string().to_string()).to_number(),
            Self::Array(array) => Self::Str(array.display_string()).to_number(),
        }
    }

    /// ECMAScript ToInt32 (`EcmaScript.toInt32` semantics for the
    /// primitive cases).
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "ToInt32 result is in i32 range by construction (modulo 2^32 signed wrap)"
    )]
    pub fn to_int32(&self) -> i32 {
        let n = self.to_number();
        if n.is_nan() || n.is_infinite() || n == 0.0 {
            return 0;
        }
        let truncated = n.trunc();
        let modulo = truncated % 4_294_967_296.0;
        let signed = if modulo >= 2_147_483_648.0 {
            modulo - 4_294_967_296.0
        } else {
            modulo
        };
        signed as i32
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
        }
    }
}

impl SimpleValue for EcmaValue {
    fn is_simple_value(&self) -> bool {
        // Java ObjectType/ArrayType values are not simple
        // values; the primitive cases are.
        !matches!(self, Self::Object(_) | Self::Array(_))
    }
}

/// The set of used deobfuscations (`Set<String> usedDeobfuscations`).
pub type UsedDeobfuscations = HashSet<String>;
