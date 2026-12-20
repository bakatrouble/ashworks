//! §3 consumer mapping: `ash_xfl_compile` registration records → SWF
//! `SymbolClass` bindings / `DoAbc2` payloads / root class.
//!
//! Pure and intentionally independent of frame construction: the
//! caller decides which frame receives the symbols and ABCs (the
//! app frame in the FlexMovie path; the single frame in SimpleMovie).
//! Symbol records bind `id: char_id` with an unmerged `DoAbc2`
//! named after the simple class name. The document record is a
//! ROOT registration only — its ABC never becomes `extra_abcs`,
//! and its id-0 link is appended by the emit walk (`emit.rs`,
//! `inner.rs`) after the frame's own bindings.

use ash_xfl_compile::RegistrationRecord;

use super::{FlexExport, FlexSymbol};

/// Frame staging inputs derived from registration records.
#[derive(Debug, Clone, Default)]
pub struct RegistrationOutputs {
    /// `SymbolClass` links to append to the app frame (recorded order;
    /// the emitter applies its own `HashMap` emit walk on top).
    pub symbols: Vec<FlexSymbol>,
    /// Unmerged `DoAbc2` tags after the frame's primary ABC.
    pub extra_abcs: Vec<(String, Vec<u8>)>,
    /// Document root class (`topLevelClass` / `LinkConfig.root_class`).
    pub root_class: Option<String>,
}

impl RegistrationOutputs {
    /// Map one record stream. Symbol ids are used verbatim — id
    /// remap (writer's `remap_registration_records`) must already
    /// have been applied to `DefineSprite` ids AND these records.
    #[must_use]
    pub fn from_records(records: &[RegistrationRecord]) -> Self {
        let mut out = Self::default();
        for record in records {
            match record {
                RegistrationRecord::Symbol(symbol) => {
                    out.symbols.push(FlexSymbol {
                        id: symbol.char_id,
                        class_name: symbol.class_name.clone(),
                    });
                    out.extra_abcs
                        .push((symbol.class_name.clone(), symbol.abc.clone()));
                }
                RegistrationRecord::Linked(linked) => {
                    // Binding only: the class definition rides
                    // the primary merged ABC (driver-compiled
                    // linkage class), never an extra DoAbc2.
                    out.symbols.push(FlexSymbol {
                        id: linked.char_id,
                        class_name: linked.class_name.clone(),
                    });
                }
                RegistrationRecord::Document(document) => {
                    // char_id == 0 by construction; root link emitted
                    // last by the tag writer, never as an extra ABC.
                    debug_assert_eq!(document.char_id, 0);
                    out.root_class = Some(document.class_name.clone());
                }
            }
        }
        out
    }

    /// Parallel `(class_name, id)` pairs for the SimpleMovie path's
    /// `symbol_names`/`export_ids` vectors (`link/inner.rs:18-85`).
    #[must_use]
    pub fn simple_pairs(&self) -> Vec<(String, Option<usize>)> {
        self.symbols
            .iter()
            .map(|symbol| (symbol.class_name.clone(), None))
            .collect()
    }

    /// Numeric ids in recorded order (mirrors `export_ids`); the
    /// SimpleMovie `emit_symbol_class` zips these with `symbol_names`.
    #[must_use]
    pub fn symbol_ids(&self) -> Vec<u16> {
        self.symbols.iter().map(|symbol| symbol.id).collect()
    }

    /// Export entries are unchanged by registration: timeline
    /// symbols are symbol-bound classes, not `ExportAssets` names.
    #[must_use]
    pub fn exports(&self) -> Vec<FlexExport> {
        Vec::new()
    }
}
