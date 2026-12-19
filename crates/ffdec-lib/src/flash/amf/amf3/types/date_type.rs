// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.types.DateType`.
//!
//! Deviation: Java `toDate()` returns `java.util.Date`; the
//! port exposes the epoch milliseconds directly
//! (`to_epoch_millis`, Java `(long) val` cast).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::flash::amf::amf3::Amf3Value;

use super::Amf3ValueType;

/// AMF3 date type (Java `DateType`).
#[derive(Debug, Clone, PartialEq)]
pub struct DateType {
    val: f64,
}

impl DateType {
    /// Constructs from a date value (Java `DateType(double)`).
    #[must_use]
    pub const fn new(val: f64) -> Self {
        Self { val }
    }

    /// Date value (Java `getVal`).
    #[must_use]
    pub const fn get_val(&self) -> f64 {
        self.val
    }

    /// Sets date value (Java `setVal`).
    pub const fn set_val(&mut self, val: f64) {
        self.val = val;
    }

    /// Epoch milliseconds (Java `toDate()` epoch millis).
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (long) cast truncates toward zero by design"
    )]
    pub fn to_epoch_millis(&self) -> i64 {
        self.val as i64
    }
}

impl Amf3ValueType for DateType {}

impl fmt::Display for DateType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = Amf3Value::Date(Rc::new(RefCell::new(self.clone())));
        write!(
            f,
            "{}",
            crate::flash::exporters::amf::amf3::amf_to_string(&value)
        )
    }
}
