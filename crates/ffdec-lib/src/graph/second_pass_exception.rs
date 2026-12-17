// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.SecondPassException`:
//! carries second-pass data plus the optional first-pass result
//! out of a failed first pass (Java holds references; Rust owns).

use std::fmt;

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::second_pass_data::SecondPassData;

/// Second pass exception (Java `SecondPassException`).
pub struct SecondPassException {
    data: SecondPassData,
    first_pass_result: Option<Vec<Box<dyn GraphTargetItem>>>,
}

impl SecondPassException {
    /// Constructs with data only (Java constructor).
    #[must_use]
    pub fn new(data: SecondPassData) -> Self {
        Self::with_first_pass_result(data, None)
    }

    /// Constructs with data and first-pass result (Java
    /// constructor).
    #[must_use]
    pub fn with_first_pass_result(
        data: SecondPassData,
        first_pass_result: Option<Vec<Box<dyn GraphTargetItem>>>,
    ) -> Self {
        Self {
            data,
            first_pass_result,
        }
    }

    /// Second pass data (Java `getData()`).
    #[must_use]
    pub fn get_data(&self) -> &SecondPassData {
        &self.data
    }

    /// First pass result, or `None` when not provided (Java
    /// `getFirstPassResult()`).
    #[must_use]
    pub fn get_first_pass_result(&self) -> Option<&[Box<dyn GraphTargetItem>]> {
        self.first_pass_result.as_deref()
    }

    /// Consumes the exception, returning the data and result.
    #[must_use]
    pub fn into_parts(self) -> (SecondPassData, Option<Vec<Box<dyn GraphTargetItem>>>) {
        (self.data, self.first_pass_result)
    }
}

impl fmt::Display for SecondPassException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecondPassException")
    }
}

impl fmt::Debug for SecondPassException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecondPassException")
            .field("data", &self.data)
            .field(
                "first_pass_result_len",
                &self.first_pass_result.as_ref().map(Vec::len),
            )
            .finish()
    }
}

impl std::error::Error for SecondPassException {}
