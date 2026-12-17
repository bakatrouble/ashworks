// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.CharacterTag`
//! (Java abstract class over `Tag`): the
//! `exportName`/`classNames` state. The AS
//! conversion/export machinery of the Java class
//! is deferred with the export slices; storage
//! lives in the concrete tag structs.

use super::character_id_tag::CharacterIdTag;

/// Character tag behavior (Java abstract
/// `CharacterTag` class, core).
pub trait CharacterTag: CharacterIdTag {
    /// Export name storage (Java `exportName`).
    fn export_name(&self) -> &Option<String>;

    /// Export name storage mutably.
    fn export_name_mut(&mut self) -> &mut Option<String>;

    /// Class names storage (Java `classNames`,
    /// insertion-ordered).
    fn class_names(&self) -> &Vec<String>;

    /// Class names storage mutably.
    fn class_names_mut(&mut self) -> &mut Vec<String>;

    /// Sets class names (Java `setClassNames`:
    /// copy with dedup, order preserved).
    fn set_class_names(&mut self, class_names: Vec<String>) {
        let mut deduped: Vec<String> = Vec::new();
        for name in class_names {
            if !deduped.contains(&name) {
                deduped.push(name);
            }
        }
        *self.class_names_mut() = deduped;
    }

    /// Class names copy (Java `getClassNames`
    /// returns a copy).
    #[must_use]
    fn get_class_names(&self) -> Vec<String> {
        self.class_names().clone()
    }
}
