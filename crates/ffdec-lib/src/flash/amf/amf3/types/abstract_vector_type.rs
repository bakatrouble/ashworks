// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.AbstractVectorType`.
//!
//! Deviation: Java inheritance becomes composition — each
//! concrete vector type embeds this base struct and delegates
//! `isFixed`/`getValues`/`getSubValues` to it.

use crate::flash::amf::amf3::Amf3Value;
use crate::flash::amf::amf3::with_sub_values::WithSubValues;

use super::Amf3ValueType;

/// Base of the AMF3 vector types (Java `AbstractVectorType<T>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AbstractVectorType<T> {
    fixed: bool,
    values: Vec<T>,
}

impl<T> AbstractVectorType<T> {
    /// Constructs the base (Java `AbstractVectorType(boolean, List)`).
    #[must_use]
    pub fn new(fixed: bool, values: Vec<T>) -> Self {
        Self { fixed, values }
    }

    /// Whether fixed-size (Java `isFixed`).
    #[must_use]
    pub const fn is_fixed(&self) -> bool {
        self.fixed
    }

    /// Values (Java `getValues`).
    #[must_use]
    pub fn get_values(&self) -> &[T] {
        &self.values
    }

    /// Mutable values.
    #[must_use]
    pub fn get_values_mut(&mut self) -> &mut Vec<T> {
        &mut self.values
    }
}

impl<T: Clone + Into<Amf3Value>> WithSubValues for AbstractVectorType<T> {
    fn get_sub_values(&self) -> Vec<Amf3Value> {
        self.values.iter().cloned().map(Into::into).collect()
    }
}

impl<T> Amf3ValueType for AbstractVectorType<T> {}
