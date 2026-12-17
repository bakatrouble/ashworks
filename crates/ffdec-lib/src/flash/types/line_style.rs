// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.LINESTYLE`
//! (Java `color` is `RGB`; reads widen to `RGBA`
//! alpha 255, documented; absent in shapeNum > 3
//! upstream reads).

use crate::flash::types::rgba::Rgba;

/// Line style (Java `LINESTYLE`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LineStyle {
    /// Width in twips (Java `width`).
    pub width: i32,
    /// Color (Java `color`).
    pub color: Option<Rgba>,
}
