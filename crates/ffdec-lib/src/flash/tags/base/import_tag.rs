// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.ImportTag`.

use std::collections::{HashMap, HashSet};

use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::graph::dotted_chain::DottedChain;

/// Import-assets tag (Java `ImportTag` interface).
pub trait ImportTag {
    /// Import URL (Java `getUrl`).
    fn get_url(&self) -> &str;

    /// Sets the import URL (Java `setUrl`; tags
    /// also mark themselves modified — concrete
    /// tags port that in their inherent setter).
    fn set_url(&mut self, url: &str);

    /// Asset character ids (Java `tags`).
    fn asset_tags(&self) -> &[i32];

    /// Asset names (Java `names`).
    fn asset_names(&self) -> &[String];

    /// Assets map (Java `getAssets`: zip of
    /// tags/names into a map, later entries win).
    fn get_assets(&self) -> HashMap<i32, String> {
        self.asset_tags()
            .iter()
            .zip(self.asset_names().iter())
            .map(|(tag, name)| (*tag, name.clone()))
            .collect()
    }

    /// Single-asset name properties (Java
    /// `getNameProperties` in `ImportAssetsTag` /
    /// `ImportAssets2Tag`: `chid` + `imp` when
    /// exactly one asset; the `__Packages.` arm
    /// prints the dotted chain — SWF `None`
    /// deviation, no back-ref in the port).
    fn import_name_properties(&self, base: &HashMap<String, String>) -> HashMap<String, String> {
        let mut ret = base.clone();
        let names = self.asset_names();
        if names.len() == 1 {
            if let Some(tag) = self.asset_tags().first() {
                ret.insert("chid".to_string(), tag.to_string());
            }
            let import_name = &names[0];
            let imp = if import_name.starts_with("__Packages.") {
                DottedChain::parse_no_suffix(Some(import_name)).to_printable_string(
                    &mut HashSet::new(),
                    None,
                    false,
                )
            } else {
                format!("\"{}\"", escape_pcode_string(import_name))
            };
            ret.insert("imp".to_string(), imp);
        }
        ret
    }
}
