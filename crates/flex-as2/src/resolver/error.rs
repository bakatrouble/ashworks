//! Resolver-collected errors (message + span), converted to
//! structured diagnostics by the program builder.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/error.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): dropped the
//! `annotate-snippets` annotation rendering and the winnow
//! `ParseError` conversions (the chumsky parser already returns
//! this crate's `Diagnostic`); added `From<Diagnostic>` for
//! `#include` parse failures.

use crate::span::Span;

/// One resolver error: message text plus the source span it
/// points at (upstream `ParsingError` shape, unchanged).
#[derive(Debug, Clone)]
pub struct ParsingError {
    pub error: String,
    pub span: Span,
    /// Stable rule id carried from the originating diagnostic
    /// (parse stage); `None` for resolver-stage errors.
    pub code: Option<String>,
}

impl ParsingError {
    pub(crate) fn new(error: String, span: Span) -> Self {
        Self {
            error,
            span,
            code: None,
        }
    }
}

impl From<crate::diag::Diagnostic> for ParsingError {
    fn from(diag: crate::diag::Diagnostic) -> Self {
        Self {
            error: diag.message,
            span: diag.span.unwrap_or_default(),
            code: diag.code,
        }
    }
}
