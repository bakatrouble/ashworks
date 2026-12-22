// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ecma.ArrayType`
//! (extends `ObjectType` upstream; the port embeds the
//! empty-attributes base).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::ecma::object_type::ObjectType;
use crate::graph::model::callable::Callable;

/// ECMA array value (Java `ArrayType`).
#[derive(Debug, Clone, PartialEq)]
pub struct ArrayType {
    base: ObjectType,
    values: Vec<EcmaValue>,
}

impl ArrayType {
    /// Constructs an array from values (Java
    /// `ArrayType(List)`).
    #[must_use]
    pub fn new(values: Vec<EcmaValue>) -> Self {
        Self {
            base: ObjectType::new(std::collections::HashMap::new()),
            values,
        }
    }

    /// The empty array singleton (Java
    /// `EMPTY_ARRAY`; identity preserved per thread,
    /// as in `ObjectType::empty_object`).
    #[must_use]
    pub fn empty_array() -> Rc<Self> {
        thread_local! {
            static EMPTY_ARRAY: RefCell<Option<Rc<ArrayType>>> = const { RefCell::new(None) };
        }
        EMPTY_ARRAY.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(|| Rc::new(Self::new(Vec::new())))
                .clone()
        })
    }

    /// Element values (Java `values` field).
    #[must_use]
    pub fn values(&self) -> &[EcmaValue] {
        &self.values
    }

    /// Java `toString`: elements via
    /// `EcmaScript.toString`, comma-joined.
    #[must_use]
    pub fn display_string(&self) -> String {
        self.values
            .iter()
            .map(EcmaValue::to_string_value)
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Java `getAttribute`: `"length"` and canonical
    /// numeric indices first, then the object fallthrough.
    #[must_use]
    pub fn get_attribute(&self, name: &str) -> EcmaValue {
        if name == "length" {
            #[expect(
                clippy::cast_precision_loss,
                reason = "returns the size as Long, converted to double with the rounding by design"
            )]
            return EcmaValue::Number(self.values.len() as f64);
        }
        if !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_digit())
            && (name == "0" || !name.starts_with('0'))
            && let Ok(index) = name.parse::<usize>()
            && index < self.values.len()
        {
            return self.values[index].clone();
        }
        self.base.get_attribute(name)
    }
}

impl Callable for ArrayType {
    fn call_named(&self, method_name: &str, _args: &[EcmaValue]) -> Option<EcmaValue> {
        // Inherited ObjectType.call dispatch: toString is
        // the array join, valueOf converts it to a number.
        match method_name {
            "toString" => Some(EcmaValue::Str(self.display_string())),
            "valueOf" => Some(EcmaValue::Number(
                EcmaValue::Str(self.display_string()).to_number(),
            )),
            _ => Some(EcmaValue::Undefined),
        }
    }

    fn call(&self, _args: &[EcmaValue]) -> Option<EcmaValue> {
        Some(EcmaValue::Undefined)
    }
}
