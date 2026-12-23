// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.StopPartKind`.

/// Kind of stop part (Java `StopPartKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StopPartKind {
    /// Block close.
    BlockClose,
    /// Anything else.
    Other,
}
