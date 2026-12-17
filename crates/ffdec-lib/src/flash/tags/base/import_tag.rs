// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.base.ImportTag`.

use std::collections::HashMap;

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
}
