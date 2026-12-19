//! Program-build error aggregation.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/error.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): the upstream
//! `annotate-snippets` report rendering is replaced by this
//! crate's structured `Diagnostic` records (repo text grammar,
//! `docs/workflow/as2-rascal-design.md` §12.2); the grouping
//! (parsing errors by file, I/O errors, misc errors) and the
//! `error_unless_empty` conversion point are upstream's.

use crate::diag::{Diagnostic, Severity};
use crate::resolver::error::ParsingError;
use crate::sources::SourceSet;
use crate::span::FileId;
use indexmap::IndexMap;

/// Accumulates build errors in upstream's three buckets.
#[derive(Debug)]
pub(crate) struct ErrorSet {
    parsing: IndexMap<Option<FileId>, Vec<ParsingError>>,
    io: Vec<(String, std::io::Error)>,
    misc: Vec<String>,
}

impl Default for ErrorSet {
    fn default() -> Self {
        Self::new()
    }
}

impl ErrorSet {
    pub fn new() -> Self {
        Self {
            parsing: IndexMap::new(),
            io: vec![],
            misc: vec![],
        }
    }

    pub fn add_parsing_error(&mut self, error: ParsingError) {
        self.parsing.entry(error.span.file).or_default().push(error);
    }

    pub fn add_io_error(&mut self, filename: &str, error: std::io::Error) {
        self.io.push((filename.to_owned(), error));
    }

    pub fn add_misc_error(&mut self, error: String) {
        self.misc.push(error);
    }

    /// Convert to structured diagnostics (using `source_set` for
    /// file paths, source text and line/column derivation), or
    /// `Ok(())` when nothing was recorded.
    pub fn error_unless_empty(self, source_set: &SourceSet) -> Result<(), Error> {
        if self.io.is_empty() && self.parsing.is_empty() && self.misc.is_empty() {
            return Ok(());
        }
        let mut diagnostics: Vec<Diagnostic> = vec![];
        let mut rendered = String::new();
        for (file_id, errors) in &self.parsing {
            let source_file = file_id.and_then(|id| source_set.get_source(id));
            for error in errors {
                let diag = match source_file {
                    Some(source_file) => Diagnostic::at(
                        Some(source_file.path.clone()),
                        &source_file.source,
                        error.span,
                        Severity::Error,
                        error.error.clone(),
                        error.code.as_deref().or(Some("flex-as2.resolve")),
                    ),
                    None => Diagnostic {
                        file: None,
                        line: None,
                        column: None,
                        severity: Severity::Error,
                        message: error.error.clone(),
                        code: error
                            .code
                            .clone()
                            .or_else(|| Some("flex-as2.resolve".to_string())),
                        span: Some(error.span),
                    },
                };
                let text = match source_file {
                    Some(source_file) => diag.render_text(Some(&source_file.source)),
                    None => diag.render_text(None),
                };
                rendered.push_str(&text);
                diagnostics.push(diag);
            }
        }
        for (filename, error) in &self.io {
            let diag = Diagnostic {
                file: Some(filename.clone()),
                line: None,
                column: None,
                severity: Severity::Error,
                message: error.to_string(),
                code: Some("flex-as2.load".to_string()),
                span: None,
            };
            rendered.push_str(&diag.render_text(None));
            diagnostics.push(diag);
        }
        for error in &self.misc {
            let diag = Diagnostic {
                file: None,
                line: None,
                column: None,
                severity: Severity::Error,
                message: error.clone(),
                code: Some("flex-as2.misc".to_string()),
                span: None,
            };
            rendered.push_str(&diag.render_text(None));
            diagnostics.push(diag);
        }
        Err(Error {
            diagnostics,
            rendered,
        })
    }
}

/// A failed program build: structured diagnostics plus their
/// rendered text (repo header grammar with source excerpts).
#[derive(Debug)]
pub struct Error {
    diagnostics: Vec<Diagnostic>,
    rendered: String,
}

impl Error {
    /// Build from pre-built diagnostics (rendered with no source
    /// excerpts — for errors detected after parsing, e.g. the
    /// inline-pcode gate in `Program::compile`).
    pub(crate) fn from_diagnostics(diagnostics: Vec<Diagnostic>) -> Self {
        let rendered = diagnostics
            .iter()
            .map(|d| d.render_text(None))
            .collect::<String>();
        Self {
            diagnostics,
            rendered,
        }
    }

    /// The structured diagnostics, in emission order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Rendered text (one header + excerpt block per diagnostic).
    #[must_use]
    pub fn to_string_plain(&self) -> String {
        self.rendered.clone()
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.rendered)
    }
}

impl std::error::Error for Error {}
