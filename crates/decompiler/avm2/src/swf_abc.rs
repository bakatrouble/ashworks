// SPDX-License-Identifier: LGPL-3.0-or-later
//! ABC-facing `Swf` convenience methods (Java
//! `SWF.getAbcIndex` / `getAS3Packs` /
//! `getScriptPacksByClassNames`): kept flash-side
//! so the leaf `swf` container imports nothing
//! above it. The `Swf` type lives in `ffdec-swf`,
//! so the methods are an extension trait here.

use ffdec_graph::abc_indexing::AbcIndexing;
use ffdec_graph::trait_convert_hooks::ScriptPack;
use ffdec_swf::swf::Swf;

use super::abc::types::traits::trait_convert::script_pack::script_packs;

/// ABC-facing convenience surface on `Swf`.
pub trait SwfAbcExt {
    /// ABC index over this SWF's ABCs (Java
    /// `getAbcIndex` core).
    ///
    /// Documented deviation: Java parents the index
    /// on the player-global ABC index
    /// (`SWF.initPlayer()`); the port SWF reader
    /// loads no playerglobal, so the parent is
    /// `None` and the index covers only this SWF's
    /// ABCs. Rebuilt per call (Java caches).
    #[must_use]
    fn abc_index(&self) -> AbcIndexing;

    /// All AS3 script packs (Java `getAS3Packs`,
    /// SWF.java:3351-3365: every ABC's script packs;
    /// the duplicate-path warning is a Java log line
    /// with no port counterpart).
    #[must_use]
    fn get_as3_packs(&self) -> Vec<ScriptPack>;

    /// Script packs by class name (Java
    /// `getScriptPacksByClassNames` plain-name form:
    /// pack class path = `package.script`).
    ///
    /// Documented deviation: Java's `**`/`.*`
    /// wildcard forms of `findScriptPacksByPath` are
    /// not ported (no in-tree caller uses them; the
    /// shipped definition data carries one plain
    /// `variantClass`).
    #[must_use]
    fn get_script_packs_by_class_names(&self, class_names: &[&str]) -> Vec<ScriptPack>;
}

impl SwfAbcExt for Swf {
    fn abc_index(&self) -> AbcIndexing {
        let abcs = self.abc_list();
        AbcIndexing::with_abcs(None, &abcs)
    }

    fn get_as3_packs(&self) -> Vec<ScriptPack> {
        let mut packs = Vec::new();
        for abc in self.abc_list() {
            for script_index in 0..abc.scripts.len() {
                let script_index = i32::try_from(script_index).unwrap_or(i32::MAX);
                packs.extend(script_packs(&abc, script_index, None));
            }
        }
        packs
    }

    fn get_script_packs_by_class_names(&self, class_names: &[&str]) -> Vec<ScriptPack> {
        let mut result = Vec::new();
        for abc in self.abc_list() {
            for script_index in 0..abc.scripts.len() {
                let script_index = i32::try_from(script_index).unwrap_or(i32::MAX);
                for pack in script_packs(&abc, script_index, None) {
                    let path = if pack.package_name.is_empty() {
                        pack.script_name.clone()
                    } else {
                        format!("{}.{}", pack.package_name, pack.script_name)
                    };
                    if class_names.contains(&path.as_str()) {
                        result.push(pack);
                    }
                }
            }
        }
        result
    }
}
