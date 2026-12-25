//! Typed compc failure channel: blocks render reference-shaped text and
//! carry the structured records the CLI emits.

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedRecord;

/// One compc failure: either a single `Error:` line block or raw
/// preformatted block rows (bundle directive validation), which render
/// with a trailing blank line after each row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CompcError {
    blocks: Vec<DiagnosticBlock>,
    raw: bool,
}

impl CompcError {
    #[must_use]
    pub(crate) fn line(block: DiagnosticBlock) -> Self {
        Self {
            blocks: vec![block],
            raw: false,
        }
    }

    #[must_use]
    pub(crate) fn raw(blocks: Vec<DiagnosticBlock>) -> Self {
        Self { blocks, raw: true }
    }

    #[must_use]
    pub(crate) fn render(&self) -> String {
        if self.raw {
            let mut out = String::new();
            for block in &self.blocks {
                out.push_str(&block.render());
                out.push('\n');
            }
            out
        } else {
            self.blocks
                .first()
                .map_or_else(String::new, DiagnosticBlock::render)
        }
    }

    #[must_use]
    pub(crate) fn records(&self) -> Vec<ReportedRecord> {
        self.blocks
            .iter()
            .map(|block| block.record().clone())
            .collect()
    }

    /// Legacy `Result<_, String>` spelling for the public `library::build`
    /// seam (raw failures keep the `\u{1}` marker).
    #[must_use]
    pub(crate) fn legacy_message(&self) -> String {
        if self.raw {
            format!("\u{1}{}", self.render())
        } else {
            self.blocks
                .first()
                .map_or_else(String::new, |block| block.record().message.clone())
        }
    }
}
