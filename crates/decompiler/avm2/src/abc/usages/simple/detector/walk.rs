// SPDX-License-Identifier: LGPL-3.0-or-later
//! The detector's walker (Java anonymous `ABCWalker`
//! in `detect()`, ABCSimpleUsageDetector.java:188-522;
//! the `AbcWalker` impl lives in `hooks`).

use super::UsagesMap;

/// Walker state over the detector's usage lists
/// (Java anonymous walker capturing the detector,
/// ABCSimpleUsageDetector.java:188).
pub struct DetectorWalker<'a> {
    /// Usage lists being filled.
    pub state: &'a mut UsagesMap,
}

impl<'a> DetectorWalker<'a> {
    /// Wraps the usage lists under construction.
    #[must_use]
    pub fn new(state: &'a mut UsagesMap) -> Self {
        Self { state }
    }
}
