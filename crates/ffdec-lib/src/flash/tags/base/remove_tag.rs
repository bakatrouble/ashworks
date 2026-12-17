// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.base.RemoveTag`
//! (Java abstract class over `Tag`): the shared
//! `chid`/`exp`/`dpt` name-property and
//! export-filename logic (RemoveTag.java:44-73).
//! The `exp` segment takes the export name the
//! caller resolves via `SWF.getExportName`
//! (`flash::swf::Swf::get_export_name`); printable
//! forms pass SWF `None` (no back-ref in the
//! port — documented deviation, as elsewhere).

use std::collections::{HashMap, HashSet};

use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::graph::dotted_chain::DottedChain;

use super::depth_tag::DepthTag;

/// `Helper.escapeExportname(swf, s, quote)`
/// (Helper.java:251-256) with SWF `None`: the
/// `__Packages.` arm prints the dotted chain
/// (as3=false), otherwise the PCode-escaped name
/// optionally wrapped in quotes.
#[must_use]
pub fn escape_exportname(value: &str, quote: bool) -> String {
    if value.starts_with("__Packages.") {
        DottedChain::parse_no_suffix(Some(value)).to_printable_string(
            &mut HashSet::new(),
            None,
            false,
        )
    } else if quote {
        format!("\"{}\"", escape_pcode_string(value))
    } else {
        escape_pcode_string(value)
    }
}

/// Remove-object base behavior (Java abstract
/// `RemoveTag` class).
pub trait RemoveTag: DepthTag {
    /// Character id for naming (Java private
    /// `getCharacterId` via `instanceof
    /// CharacterIdTag`; -1 otherwise).
    fn remove_character_id(&self) -> i32 {
        -1
    }

    /// Name properties without export context
    /// (Java `getNameProperties` with a null
    /// `SWF.getExportName` result).
    fn remove_name_properties(&self, base: &HashMap<String, String>) -> HashMap<String, String> {
        self.remove_name_properties_with_export(base, None)
    }

    /// Name properties (Java `getNameProperties`,
    /// RemoveTag.java:44-57): `chid` (when not -1),
    /// `exp` (escaped, quoted) when the resolved
    /// export name is present, then `dpt`.
    fn remove_name_properties_with_export(
        &self,
        base: &HashMap<String, String>,
        export_name: Option<&str>,
    ) -> HashMap<String, String> {
        let mut ret = base.clone();
        let character_id = self.remove_character_id();
        if character_id != -1 {
            ret.insert("chid".to_string(), character_id.to_string());
        }
        if let Some(export_name) = export_name {
            ret.insert("exp".to_string(), escape_exportname(export_name, true));
        }
        ret.insert("dpt".to_string(), self.get_depth().to_string());
        ret
    }

    /// Export file name without export context
    /// (Java `getExportFileName` with a null
    /// `SWF.getExportName` result).
    fn remove_export_file_name(&self, base_name: &str) -> String {
        self.remove_export_file_name_with_export(base_name, None)
    }

    /// Export file name (Java `getExportFileName`,
    /// RemoveTag.java:60-73): base, optional
    /// `_chid`, optional raw `_exportName`, then
    /// `_depth`.
    fn remove_export_file_name_with_export(
        &self,
        base_name: &str,
        export_name: Option<&str>,
    ) -> String {
        use std::fmt::Write as _;
        let mut result = base_name.to_string();
        let character_id = self.remove_character_id();
        if character_id != -1 {
            let _ = write!(result, "_{character_id}");
        }
        if let Some(export_name) = export_name {
            let _ = write!(result, "_{export_name}");
        }
        let _ = write!(result, "_{}", self.get_depth());
        result
    }
}
