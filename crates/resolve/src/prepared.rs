//! Prepared emission entry (split from `asc_lower` for the
//! line cap): the patched program, record-phase deltas, and
//!  passthrough payload bytes for SWC units.

use crate::CompilationUnit;

use crate::records;

/// Prepared emission for one unit (split): the patched
/// program plus the record-phase deltas. `prepare_finish`
/// computes both without mutating the unit; the driver (or the
/// serial `finish_generate_with` wrapper) applies `records` at
/// the serial recording point, then `emit_prepared` emits ABC
/// from the unit's driver-filled fields.
#[derive(Debug)]
pub struct PreparedGenerate {
    pub patched: ash_asc_parser::ast::Program,
    pub records: records::GenerateRecords,
    pub source_eof_line: u32,
    /// Debug line remap computed by the adapter prologue
    /// (MXML document units only; `None` elsewhere).
    pub debug_line_map: Option<Vec<Option<u32>>>,
    /// Passthrough payload bytes (SWC/ABC units only,:
    /// their `generate` has no finish tail, so the prepared
    /// tree stays empty and emit assigns these bytes).
    pub payload: Option<std::sync::Arc<Vec<u8>>>,
    /// Record-phase source-path probes (union:
    /// captured on the prepare worker thread, applied to the
    /// unit at replay so the generate payload can store them).
    pub probes: Vec<crate::resolve::ProbeRecord>,
}

impl PreparedGenerate {
    /// Replay the record deltas onto `unit` (see
    /// `records::GenerateRecords::apply`).
    pub fn apply_records(&self, unit: &mut CompilationUnit) {
        self.records.apply(unit);
        unit.parse_probes.clone_from(&self.probes);
    }

    /// Payload-only prepared entry (SWC passthrough):
    /// empty patched tree + empty records + payload bytes.
    #[must_use]
    pub fn payload_only(payload: Option<std::sync::Arc<Vec<u8>>>) -> Self {
        PreparedGenerate {
            patched: ash_asc_parser::ast::Program {
                id: ash_asc_parser::ast::UNNUMBERED_NODE,
                packages: Vec::new(),
                statements: Vec::new(),
                span: ash_asc_parser::lexer::Span {
                    offset: 0,
                    len: 0,
                    line: 1,
                    column: 1,
                },
            },
            records: records::GenerateRecords::default(),
            source_eof_line: 0,
            debug_line_map: None,
            payload,
            probes: Vec::new(),
        }
    }

    /// Passthrough payload bytes, if any (SWC units).
    #[must_use]
    pub fn payload(&self) -> Option<&std::sync::Arc<Vec<u8>>> {
        self.payload.as_ref()
    }

    /// Attach clone-diffed prologue mutations (non-Asc adapters).
    pub fn set_prologue_diff(&mut self, snapshot: &CompilationUnit, clone: &CompilationUnit) {
        self.records.prologue = Some(records::prologue_diff(snapshot, clone));
    }

    /// Attach the prologue-computed debug line remap (MXML).
    pub fn set_debug_line_map(&mut self, map: Option<Vec<Option<u32>>>) {
        self.debug_line_map = map;
    }

    /// The prologue-computed debug line remap, if any.
    #[must_use]
    pub fn debug_line_map(&self) -> Option<&Vec<Option<u32>>> {
        self.debug_line_map.as_ref()
    }

    /// Fold the adapter prologue deltas (diagnostic render, frame
    /// metadata) into the records (Asc `generate` prologue).
    pub fn set_prologue(
        &mut self,
        generated_text: String,
        extra_classes: Vec<ash_ids::QName>,
        frame_loader_class: Option<String>,
    ) {
        self.records.generated_text = Some(generated_text);
        self.records.extra_classes = extra_classes;
        self.records.frame_loader_class = frame_loader_class;
    }
}
