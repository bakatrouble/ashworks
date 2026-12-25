//! Typed per-unit diagnostics (S5 `Diags` group).
//!
//! Entries are the pre-rendered text blocks the sub-compiler passes
//! produce (`adapters/report.rs` shapes): the rendered text is the
//! Java-visible artifact and travels verbatim. `code` is the stable
//! rule id a producer stamps when it has one; it is never derived
//! by parsing the rendered text (see `flex-compiler` diagnostics
//! docs), so today's producers leave it `None`.

use serde::{Deserialize, Serialize};
use std::fmt;

/// One non-fatal unit diagnostic: rendered block plus optional
/// producer-stamped rule id and the typed record the block renders
/// from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Rendered text block, printed verbatim in driver order.
    pub text: String,
    /// Stable rule id when the producer stamped one.
    pub code: Option<String>,
    /// Structured record the text block was rendered from, when the
    /// producer carried one (used by the structured overlay).
    pub record: Option<crate::ReportedRecord>,
}

impl Diagnostic {
    /// Rendered block with no stamped code (every in-tree producer
    /// today renders text only).
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            code: None,
            record: None,
        }
    }

    /// Rendered block with a producer-stamped code.
    #[must_use]
    pub fn with_code(text: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            code: Some(code.into()),
            record: None,
        }
    }

    /// Rendered block paired with the typed record it was rendered
    /// from (the code comes from the record).
    #[must_use]
    pub fn with_record(text: impl Into<String>, record: crate::ReportedRecord) -> Self {
        Self {
            code: record.code.clone(),
            text: text.into(),
            record: Some(record),
        }
    }

    /// The structured record carried beside the text, when typed.
    #[must_use]
    pub fn record(&self) -> Option<&crate::ReportedRecord> {
        self.record.as_ref()
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl From<String> for Diagnostic {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&str> for Diagnostic {
    fn from(text: &str) -> Self {
        Self::new(text.to_string())
    }
}

/// Ordered per-unit diagnostics (driver order is print order).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diags {
    pub list: Vec<Diagnostic>,
}

impl Diags {
    #[must_use]
    pub fn new() -> Self {
        Self { list: Vec::new() }
    }

    pub fn push_text(&mut self, text: String) {
        self.list.push(Diagnostic::new(text));
    }

    pub fn push_diag(&mut self, diag: Diagnostic) {
        self.list.push(diag);
    }

    pub fn extend_texts(&mut self, texts: impl IntoIterator<Item = String>) {
        self.list.extend(texts.into_iter().map(Diagnostic::new));
    }

    /// Push a rendered block paired with its typed record.
    pub fn push_record(&mut self, text: String, record: crate::ReportedRecord) {
        self.list.push(Diagnostic::with_record(text, record));
    }

    /// Structured records carried by the unit diagnostics, in order.
    #[must_use]
    pub fn records(&self) -> Vec<crate::ReportedRecord> {
        self.list
            .iter()
            .filter_map(|diag| diag.record.clone())
            .collect()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Diagnostic> {
        self.list.iter()
    }

    /// Rendered texts, for hashing/printing boundaries.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|diag| diag.text.as_str())
    }
}

impl<'a> IntoIterator for &'a Diags {
    type Item = &'a Diagnostic;
    type IntoIter = std::slice::Iter<'a, Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}

impl IntoIterator for Diags {
    type Item = Diagnostic;
    type IntoIter = std::vec::IntoIter<Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.list.into_iter()
    }
}
