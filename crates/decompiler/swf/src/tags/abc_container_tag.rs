// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.ABCContainerTag`.
//! Documented deviation: `getSwf()` is omitted
//! (tags carry no SWF back-reference in the port
//! yet — see `Tag` module doc). The decoded ABC
//! uses the in-tree `ash_abc_core::structured::Abc` like
//! the rest of the port.

use ash_abc_core::structured::Abc;

/// ABC-bearing tag (Java `ABCContainerTag`).
pub trait AbcContainerTag {
    /// Decoded ABC (Java `getABC`).
    fn get_abc(&self) -> Option<&Abc>;

    /// Sets the decoded ABC (Java `setABC`).
    fn set_abc(&mut self, abc: Option<Abc>);

    /// Comparison (Java `Comparable` via
    /// `compareTo`; ported tags return 0 like
    /// upstream `DoABCTag`).
    fn compare_to(&self, _other: &dyn AbcContainerTag) -> i32 {
        0
    }
}
