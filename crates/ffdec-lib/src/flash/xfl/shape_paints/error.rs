// SPDX-License-Identifier: LGPL-3.0-or-later
//! Layout split of `ShapePaints`: the typed
//! failure (FLEX-240).

/// Shape-paints failure (FLEX-240; Java
/// `IllegalArgumentException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShapePaintsError {
    /// A cubic path segment reached the record builder.
    #[error("Unexpected SWF path segment CubicTo")]
    UnexpectedCubicSegment,
}
