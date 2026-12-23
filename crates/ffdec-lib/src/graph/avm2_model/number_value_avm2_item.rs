// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NumberValueAVM2Item`:
//! abstract numeric value base (Java class with only a
//! constructor + `isSimpleValue`); ported as a marker trait
//! over `Avm2Item` (the `SimpleValue` supertrait of
//! `GraphTargetItem` carries the simple-value behavior).

use super::avm2_item::Avm2Item;

/// Numeric AVM2 value marker (Java `NumberValueAVM2Item`).
pub trait NumberValueAvm2Item: Avm2Item {}
