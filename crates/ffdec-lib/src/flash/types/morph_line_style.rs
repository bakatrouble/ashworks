// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHLINESTYLE`.

use crate::flash::types::rgba::Rgba;

/// Morph line style (Java `MORPHLINESTYLE`).
#[derive(Debug, Clone, Default)]
pub struct MorphLineStyle {
    /// Start width (Java `startWidth`).
    pub start_width: i32,
    /// End width (Java `endWidth`).
    pub end_width: i32,
    /// Start color (Java `startColor`).
    pub start_color: Rgba,
    /// End color (Java `endColor`).
    pub end_color: Rgba,
}
