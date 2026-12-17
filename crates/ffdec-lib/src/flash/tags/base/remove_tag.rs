// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.RemoveTag`
//! (Java abstract class over `Tag`): the shared
//! `chid`/`dpt` name-property and export-filename
//! logic. Documented deviation: the `exp` export
//! name entries need `SWF.getExportName` (SWF
//! container pending) and are skipped.

use std::collections::HashMap;

use super::depth_tag::DepthTag;

/// Remove-object base behavior (Java abstract
/// `RemoveTag` class).
pub trait RemoveTag: DepthTag {
    /// Character id for naming (Java private
    /// `getCharacterId` via `instanceof
    /// CharacterIdTag`; -1 otherwise).
    fn remove_character_id(&self) -> i32 {
        -1
    }

    /// Name properties (Java `getNameProperties`):
    /// `chid` (when not -1) and `dpt`; `exp`
    /// deferred (see module doc).
    fn remove_name_properties(&self, base: &HashMap<String, String>) -> HashMap<String, String> {
        let mut ret = base.clone();
        let character_id = self.remove_character_id();
        if character_id != -1 {
            ret.insert("chid".to_string(), character_id.to_string());
        }
        ret.insert("dpt".to_string(), self.get_depth().to_string());
        ret
    }

    /// Export file name (Java `getExportFileName`):
    /// base, optional `_chid`, then `_depth`; the
    /// export-name segment is deferred (see module
    /// doc).
    fn remove_export_file_name(&self, base_name: &str) -> String {
        use std::fmt::Write as _;
        let mut result = base_name.to_string();
        let character_id = self.remove_character_id();
        if character_id != -1 {
            let _ = write!(result, "_{character_id}");
        }
        let _ = write!(result, "_{}", self.get_depth());
        result
    }
}
