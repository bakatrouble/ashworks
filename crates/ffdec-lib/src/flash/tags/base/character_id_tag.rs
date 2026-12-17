// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.CharacterIdTag`
//! (Java marker sub-interface of `HasCharacterId`).

use crate::flash::types::has_character_id::HasCharacterId;

/// Tag carrying a character id (Java
/// `CharacterIdTag` interface).
pub trait CharacterIdTag: HasCharacterId {}
