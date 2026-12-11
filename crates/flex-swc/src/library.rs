//! `library.swf` → ASC compile-input index — port of `SwcLibrary.parse()`.
//!
//! The catalog gives scripts, defs and deps, but the ABC bytecode lives
//! only in `library.swf`: `SwcScript.getABC()` calls `library.parse()`,
//! which walks the SWF's `DoABC` tags (joining each tag's `name` to the
//! script of the same name) and the `SymbolClass` table (joining class
//! names to `DefineTag`s). This module is that join, over Ruffle `swf` 0.4:
//!
//! * `DoABC2 { name, data }` → `abc_by_script[name] = data` (last wins,
//!   matching Java's `setABC` overwrite).
//! * `DoABC(data)` (v1, unnamed — `SwcLibrary.getScript` asserts DoABC2)
//!   → collected separately in [`LibrarySwfIndex::unnamed_abcs`].
//! * `SymbolClass` links → [`LibrarySwfIndex::symbol_class`]
//!   (`className` in dot form → character id) plus the reverse index.
//! * `FrameLabel` names → [`LibrarySwfIndex::labels`] (the `FNORD` release
//!   hash check reads frame labels; the hash itself is linker business).
//!
//! Gap (documented, linker-side): `SwcLibrary.getSymbolClasses` walks
//! `DefineTag.getReferences()` transitively. That reference graph needs
//! decoded Define tags and lives with the linker; here every def resolves
//! to its script's ABC plus the library-wide SymbolClass closure, which is
//! a superset of the exact reference set.

use std::collections::HashMap;

/// Decode an SWF string lossily as UTF-8 (DoABC2 names and SymbolClass
/// class names are ASCII/UTF-8 in every real `library.swf`).
fn swf_str(s: &swf::SwfStr) -> String {
    s.to_string_lossy(swf::UTF_8)
}

/// `library.swf` index build failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryIndexError {
    /// Ruffle `swf` error (decompress or parse), as a string.
    Swf(String),
}

impl std::fmt::Display for LibraryIndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibraryIndexError::Swf(e) => write!(f, "library.swf parse error: {e}"),
        }
    }
}

impl std::error::Error for LibraryIndexError {}

/// Parsed `library.swf`: ABC bytes per script plus the SymbolClass table.
#[derive(Debug, Default, Clone)]
pub struct LibrarySwfIndex {
    /// `DoABC2.name` → ABC bytecode (last tag wins on repeats).
    pub abc_by_script: HashMap<String, Vec<u8>>,
    /// Script names in first-seen tag order.
    pub script_order: Vec<String>,
    /// Unnamed `DoABC` (v1) payloads, in stream order.
    pub unnamed_abcs: Vec<Vec<u8>>,
    /// `SymbolClass` class name (dot form, as stored) → character id.
    pub symbol_class: HashMap<String, u16>,
    /// `(class name, character id)` in stream order.
    pub symbol_classes: Vec<(String, u16)>,
    /// Character id → class names (reverse of `symbol_class`).
    pub classes_by_id: HashMap<u16, Vec<String>>,
    /// Frame labels, in stream order.
    pub labels: Vec<String>,
    /// SWF version from the header.
    pub swf_version: u8,
    /// Number of tags walked (excluding the implicit `End`).
    pub num_tags: usize,
}

impl LibrarySwfIndex {
    /// Build the index from raw `library.swf` bytes (any compression).
    pub fn parse(swf_bytes: &[u8]) -> Result<Self, LibraryIndexError> {
        let buf = flex_swf::limits::decompress_swf_checked(swf_bytes)
            .map_err(|e| LibraryIndexError::Swf(e.to_string()))?;
        let movie = swf::parse_swf(&buf).map_err(|e| LibraryIndexError::Swf(e.to_string()))?;
        let mut index = LibrarySwfIndex {
            swf_version: movie.header.swf_header().version,
            num_tags: movie.tags.len(),
            ..LibrarySwfIndex::default()
        };
        for tag in &movie.tags {
            match tag {
                swf::Tag::DoAbc(data) => {
                    index.unnamed_abcs.push(data.to_vec());
                }
                swf::Tag::DoAbc2(do_abc) => {
                    let name = swf_str(do_abc.name);
                    if !index.abc_by_script.contains_key(&name) {
                        index.script_order.push(name.clone());
                    }
                    // Last wins, like `SwcScript.setABC` overwriting.
                    index.abc_by_script.insert(name, do_abc.data.to_vec());
                }
                swf::Tag::SymbolClass(links) => {
                    for link in links {
                        let class = swf_str(link.class_name);
                        index.symbol_class.insert(class.clone(), link.id);
                        index.symbol_classes.push((class.clone(), link.id));
                        index.classes_by_id.entry(link.id).or_default().push(class);
                    }
                }
                swf::Tag::FrameLabel(label) => {
                    index.labels.push(swf_str(label.label));
                }
                _ => {}
            }
        }
        Ok(index)
    }

    /// ABC bytes for one DoABC2 script name (`catalog <script name>`).
    pub fn abc_for_script(&self, script_name: &str) -> Option<&[u8]> {
        self.abc_by_script.get(script_name).map(Vec::as_slice)
    }

    /// Character id of a SymbolClass name (`:`-insensitive, like
    /// `SwcLibrary.getSymbol`).
    #[must_use]
    pub fn symbol_id(&self, class_name: &str) -> Option<u16> {
        self.symbol_class.get(class_name).copied().or_else(|| {
            self.symbol_class
                .get(&crate::names::to_dot(class_name))
                .copied()
        })
    }

    /// Class names in this library, as colon-form defs (the form
    /// `getSymbolClasses` reports via `NameFormatter.toColon`).
    #[must_use]
    pub fn symbol_def_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .symbol_classes
            .iter()
            .map(|(c, _)| crate::names::to_colon(c))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// Number of scripts carrying ABC bytes.
    #[must_use]
    pub fn script_count(&self) -> usize {
        self.abc_by_script.len()
    }
}
