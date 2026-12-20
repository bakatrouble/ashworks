// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.types.traits.TraitType`
//! over in-tree `ash_abc_core::structured::Trait` (Java
//! `instanceof` dispatch becomes a tag dispatch:
//! method/getter/setter traits are
//! `TraitMethodGetterSetter`, slot/const traits
//! are `TraitSlotConst`; class/function traits
//! hit no branch and return `null` upstream).

/// Trait type (Java `TraitType` enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TraitType {
    /// Method/getter/setter trait.
    Method,
    /// Slot (var) trait.
    Var,
    /// Const trait.
    Const,
    /// Initializer pseudo-trait.
    Initializer,
    /// Script initializer pseudo-trait.
    ScriptInitializer,
}

impl TraitType {
    /// Trait type for a trait (Java
    /// `getTypeForTrait`; `None` for Java `null`:
    /// class/function/other tags).
    #[must_use]
    pub fn get_type_for_trait(trait_: &ash_abc_core::structured::Trait) -> Option<Self> {
        match trait_.tag() {
            // TraitMethodGetterSetter (method/getter/setter).
            1..=3 => Some(Self::Method),
            // TraitSlotConst (slot=var, const=const).
            0 => Some(Self::Var),
            6 => Some(Self::Const),
            _ => None,
        }
    }
}
