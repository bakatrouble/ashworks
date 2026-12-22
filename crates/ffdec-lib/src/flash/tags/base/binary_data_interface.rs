// SPDX-License-Identifier: LGPL-3.0-or-later
//! `BinaryDataInterface` parent-chain naming
//! (Java `tags/base/BinaryDataInterface.java:18-147`;
//! `PackedBinaryData.java:184-257`,
//! `DefineBinaryDataTag.java:255-297`): the
//! interface naming methods inherent on both
//! implementors. The Java parent walk reads the
//! recorded ancestor chain + root snapshot (see
//! `packed_binary_data` module doc for the
//! owned-chain adaptation).

use std::collections::HashSet;

use crate::flash::packers::packer::{Packer, PackerKind};
use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;
use crate::graph::dotted_chain::DottedChain;

use super::packed_binary_data::PackedBinaryData;

impl PackedBinaryData {
    /// Closest ancestor packer (Java `parent`
    /// level of the naming walks); `None` when
    /// no parent was recorded.
    fn parent_packer(&self) -> Option<PackerKind> {
        self.ancestor_packers.last().copied()
    }

    /// Path identifier (Java `getPathIdentifier`,
    /// PackedBinaryData.java:189-191): only the
    /// immediate parent packer, upstream quirk
    /// preserved.
    #[must_use]
    pub fn get_path_identifier(&self) -> String {
        format!("(Data - {})", self.parent_packer().map_or("", |p| p.name()))
    }

    /// Display name (Java `toString`,
    /// PackedBinaryData.java:184-186; same text
    /// as `getPathIdentifier`).
    #[must_use]
    pub fn display_name(&self) -> String {
        self.get_path_identifier()
    }

    /// Storages path identifier (Java
    /// `getStoragesPathIdentifier`,
    /// PackedBinaryData.java:194-196).
    #[must_use]
    pub fn get_storages_path_identifier(&self) -> String {
        format!(
            "data-{}",
            self.parent_packer().map_or("", |p| p.identifier())
        )
    }

    /// Top-level binary data character id (Java
    /// `getTopLevelBinaryData`,
    /// PackedBinaryData.java:199-205 walks to the
    /// first non-packed parent; port returns its
    /// character id, `None` for a standalone
    /// chain without a seeded root).
    #[must_use]
    pub fn top_level_character_id(&self) -> Option<i32> {
        self.root.as_ref().map(|root| root.character_id)
    }

    /// Export file name (Java
    /// `getExportFileName`, PackedBinaryData.java:208-218):
    /// root stem, then ancestor packer identifiers
    /// root-first, joined `_`.
    #[must_use]
    pub fn get_export_file_name(&self) -> String {
        let mut parts: Vec<String> = self
            .ancestor_packers
            .iter()
            .map(|packer| packer.identifier().to_string())
            .collect();
        if let Some(root) = &self.root
            && !root.export_file_name.is_empty()
        {
            parts.insert(0, root.export_file_name.clone());
        }
        parts.join("_")
    }

    /// Character export file name (Java
    /// `getCharacterExportFileName`,
    /// PackedBinaryData.java:221-232): as
    /// `getExportFileName` over the root character
    /// stem.
    #[must_use]
    pub fn get_character_export_file_name(&self) -> String {
        let mut parts: Vec<String> = self
            .ancestor_packers
            .iter()
            .map(|packer| packer.identifier().to_string())
            .collect();
        if let Some(root) = &self.root
            && !root.character_export_file_name.is_empty()
        {
            parts.insert(0, root.character_export_file_name.clone());
        }
        parts.join("_")
    }

    /// Name (Java `getName`, PackedBinaryData.java:235-245):
    /// root name, then ancestor packer names
    /// root-first, joined ` / `.
    #[must_use]
    pub fn get_name(&self) -> String {
        let mut parts: Vec<String> = self
            .ancestor_packers
            .iter()
            .map(|packer| packer.name().to_string())
            .collect();
        if let Some(root) = &self.root
            && !root.name.is_empty()
        {
            parts.insert(0, root.name.clone());
        }
        parts.join(" / ")
    }

    /// Class export file name (Java
    /// `getClassExportFileName`,
    /// PackedBinaryData.java:248-257): each
    /// level's storages path identifier root-first,
    /// then the top-level tag's stem
    /// (`DefineBinaryDataTag.getClassExportFileName`,
    /// DefineBinaryDataTag.java:290-293: printable
    /// dotted chain; the port passes `None` SWF,
    /// as elsewhere — documented deviation).
    #[must_use]
    pub fn get_class_export_file_name(&self, class_name: &str) -> String {
        let mut parts: Vec<String> = self
            .ancestor_packers
            .iter()
            .map(|packer| format!("data-{}", packer.identifier()))
            .collect();
        parts.push(binary_data_class_export_stem(class_name));
        parts.join("_")
    }
}

/// Top-level class export stem (Java
/// `DefineBinaryDataTag.getClassExportFileName`,
/// DefineBinaryDataTag.java:290-293): printable
/// dotted chain of the class name. The port
/// passes `None` SWF (no back-ref), as in the
/// other printable delegations.
#[must_use]
pub fn binary_data_class_export_stem(class_name: &str) -> String {
    DottedChain::parse_no_suffix(Some(class_name)).to_printable_string(
        &mut HashSet::new(),
        None,
        true,
    )
}

impl DefineBinaryDataTag {
    /// Path identifier (Java `getPathIdentifier`,
    /// DefineBinaryDataTag.java:265-267).
    #[must_use]
    pub fn get_path_identifier(&self) -> String {
        format!("DefineBinaryData ({})", self.character_id)
    }

    /// Storages path identifier (Java
    /// `getStoragesPathIdentifier`,
    /// DefineBinaryDataTag.java:270-272).
    #[must_use]
    pub fn get_storages_path_identifier(&self) -> String {
        format!("binaryData[{}]", self.character_id)
    }

    /// Top-level binary data (Java
    /// `getTopLevelBinaryData` returns `this`,
    /// DefineBinaryDataTag.java:275-277; the port
    /// returns the character id — see
    /// `PackedBinaryData` module doc).
    #[must_use]
    pub const fn top_level_character_id(&self) -> i32 {
        self.character_id
    }

    /// Export file name (Java
    /// `CharacterTag.getExportFileName`,
    /// CharacterTag.java:123-136 over
    /// `Tag.getExportFileName` = the tag name):
    /// raw export/class segments, upstream.
    #[must_use]
    pub fn get_export_file_name(&self) -> String {
        let mut result = format!("{}_{}", Self::NAME, self.character_id);
        if let Some(export_name) = &self.export_name {
            result.push('_');
            result.push_str(export_name);
        }
        if self.class_names.len() == 1 {
            result.push('_');
            result.push_str(&self.class_names[0]);
        }
        result
    }

    /// Character export file name (Java
    /// `CharacterTag.getCharacterExportFileName`,
    /// CharacterTag.java:139-152): id, raw export
    /// segment (deobfuscation escaping deferred
    /// port-wide, see `exporters::exported_file`),
    /// printable single class segment (SWF `None`
    /// deviation as elsewhere).
    #[must_use]
    pub fn get_character_export_file_name(&self) -> String {
        let mut result = self.character_id.to_string();
        if let Some(export_name) = &self.export_name {
            result.push('_');
            result.push_str(export_name);
        }
        if self.class_names.len() == 1 {
            result.push('_');
            result.push_str(&binary_data_class_export_stem(&self.class_names[0]));
        }
        result
    }

    /// Name (Java `Tag.getName` over
    /// `CharacterTag.getNameProperties`,
    /// Tag.java:193-208, CharacterTag.java:96-119):
    /// `chid`/`exp`/`cls` in Java order; the
    /// `nm` NameCharacterTag lookup needs the SWF
    /// back-ref and is omitted (documented).
    /// `exp` uses `escapeExportname(..., true)`
    /// with SWF `None` (the `__Packages.` arm
    /// prints the dotted chain).
    #[must_use]
    pub fn get_name(&self) -> String {
        use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
        let mut props: Vec<String> = Vec::new();
        if self.character_id > -1 {
            props.push(format!("chid: {}", self.character_id));
        }
        if let Some(export_name) = &self.export_name {
            let escaped = if export_name.starts_with("__Packages.") {
                // Java `escapeExportname` __Packages arm:
                // printable dotted chain, as3=false.
                DottedChain::parse_no_suffix(Some(export_name)).to_printable_string(
                    &mut HashSet::new(),
                    None,
                    false,
                )
            } else {
                format!("\"{}\"", escape_pcode_string(export_name))
            };
            props.push(format!("exp: {escaped}"));
        }
        if !self.class_names.is_empty() {
            let escaped: Vec<String> = self
                .class_names
                .iter()
                .map(|name| binary_data_class_export_stem(name))
                .collect();
            props.push(format!("cls: {}", escaped.join(", ")));
        }
        if props.is_empty() {
            Self::NAME.to_string()
        } else {
            format!("{} ({})", Self::NAME, props.join(", "))
        }
    }

    /// Class export file name (Java
    /// `getClassExportFileName`,
    /// DefineBinaryDataTag.java:290-293):
    /// printable dotted chain (SWF `None`
    /// deviation as elsewhere).
    #[must_use]
    pub fn get_class_export_file_name(&self, class_name: &str) -> String {
        binary_data_class_export_stem(class_name)
    }
}
