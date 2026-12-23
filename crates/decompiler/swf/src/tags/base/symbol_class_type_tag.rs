// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.SymbolClassTypeTag`
//! (Java abstract class over `Tag`): the shared
//! tag-to-name map construction.

use std::collections::HashMap;

/// Symbol-class base behavior (Java abstract
/// `SymbolClassTypeTag` class).
pub trait SymbolClassTypeTag {
    /// Character ids (Java `tags`).
    fn symbol_tags(&self) -> &[i32];

    /// Symbol names (Java `names`).
    fn symbol_names(&self) -> &[String];

    /// Tag-to-name map (Java `getTagToNameMap`:
    /// first occurrence wins for both id and name).
    fn get_tag_to_name_map(&self) -> HashMap<i32, String> {
        let mut export_names: HashMap<i32, String> = HashMap::new();
        for (tag_id, name) in self.symbol_tags().iter().zip(self.symbol_names().iter()) {
            if !export_names.contains_key(tag_id) && !export_names.values().any(|v| v == name) {
                export_names.insert(*tag_id, name.clone());
            }
        }
        export_names
    }
}
