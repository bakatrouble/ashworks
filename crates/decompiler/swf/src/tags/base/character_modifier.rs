// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.CharacterModifier`
//! (Java marker sub-interface of `CharacterIdTag`).

use super::character_id_tag::CharacterIdTag;

/// Character-modifying tag (Java `CharacterModifier`
/// interface).
pub trait CharacterModifier: CharacterIdTag {}
