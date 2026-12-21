//! `ash-as2-print`: the AS2 AST printer — `ash-as2` trees to
//! source text through the shared [`ash_doc_ir`] document IR.
//!
//! The printer is canonical where the AST has already forgotten
//! the source spelling: strings always use double quotes with the
//! one escape rule the AS2 string decoder round-trips, statements
//! always end with `;`, numeric literals keep their parser raw
//! spelling, and parentheses come from the AST `Parenthesis`
//! nodes (the printer never invents precedence parentheses — see
//! the module docs of `expr` for the shapes the parser's
//! precedence rotation rebuilds). Comments and blank lines come
//! from the `NodeId`-keyed [`TriviaTable`] side table built by
//! [`TriviaTable::collect`] over the same parse; synthesized
//! (unnumbered) nodes have no trivia. Build the table over the
//! token stream with `Newline` tokens excluded (the grammar
//! skips newlines everywhere; including them splits every gap
//! at line boundaries and loses blank lines and own-line block
//! comments). The AS2 table assigns one lexer gap to every node
//! starting at its first token, so the printer claims each
//! gap's segments once (leading lines at line starts, inline
//! splices mid-line, trailing only at the end of a statement
//! list) instead of re-emitting shared gaps.
//! Keyword operators (`eq`, `and`, …) print with their keyword
//! spelling; `delete`/`typeof`/`void` operands print flat, which
//! the parser's leftmost-rewrite reproduces exactly for parsed
//! trees.
//!
//! ```
//! use ash_as2::{FileId, parse_document};
//! use ash_print::as2::{PrintOptions, print_document};
//!
//! let parsed = parse_document("var x:int=1;", FileId::new(0), None).unwrap();
//! assert_eq!(
//!     print_document(&parsed, &PrintOptions::default()),
//!     "var x: int = 1;\n"
//! );
//! ```
//!
//! Licensed under the Apache License, Version 2.0; see the
//! repository root `LICENSE`.

mod decl;
mod edges;
mod expr;
mod flow;
mod stmt;
mod text;
mod trivia;

use ash_as2::ast::{Document, TriviaTable};
use std::cell::RefCell;
use std::collections::HashSet;

/// Print options, mirroring the relevant `ash-as3-print`
/// `PrintOptions` knobs (Royale `asformat` spellings). There are
/// no package or metadata options: AS2 has neither. Semicolons
/// are not an option: the printer always emits `;`. Quote style
/// is not an option either: strings are always double-quoted.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "public option fields mirror Royale's boolean formatter settings"
)]
pub struct PrintOptions {
    /// Indent with spaces instead of tabs (default true).
    pub insert_spaces: bool,
    /// Spaces per indentation level (default 4).
    pub tab_size: usize,
    /// Maximum line width before groups break (default 80).
    pub max_width: usize,
    /// Put the opening brace on a new line (default false).
    pub open_brace_new_line: bool,
    /// Put `else`/`catch`/`finally` on a new line (default false).
    pub insert_new_line_else: bool,
    /// Space after `;` in `for` headers (default true).
    pub insert_space_for_loop_semicolon: bool,
    /// Space between control-flow keywords and `(` (default true).
    pub insert_space_control_flow_keywords: bool,
    /// Space after `function` for anonymous functions (default false).
    pub insert_space_anonymous_function_keyword: bool,
    /// Spaces around symbolic binary operators (default true).
    /// A space is still inserted where omitting it would merge two
    /// tokens (`a- -b`), and word operators (`eq`, `instanceof`, …)
    /// are always spaced.
    pub insert_space_binary_operators: bool,
    /// Space after commas (default true).
    pub insert_space_comma_delimiter: bool,
    /// Space after `:` in type annotations (default true).
    pub insert_space_after_type_colon: bool,
    /// Line comments start with `// ` (default true).
    pub insert_space_line_comment: bool,
    /// Collapse empty blocks to `{}` (default false).
    pub collapse_empty_blocks: bool,
    /// Indent switch clause bodies past their label (default true).
    pub indent_switch_contents: bool,
    /// Cap on preserved blank lines from trivia (default 2).
    pub max_preserve_new_lines: usize,
    /// End file output with a newline (default true).
    pub insert_final_new_line: bool,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            insert_spaces: true,
            tab_size: 4,
            max_width: 80,
            open_brace_new_line: false,
            insert_new_line_else: false,
            insert_space_for_loop_semicolon: true,
            insert_space_control_flow_keywords: true,
            insert_space_anonymous_function_keyword: false,
            insert_space_binary_operators: true,
            insert_space_comma_delimiter: true,
            insert_space_after_type_colon: true,
            insert_space_line_comment: true,
            collapse_empty_blocks: false,
            indent_switch_contents: true,
            max_preserve_new_lines: 2,
            insert_final_new_line: true,
        }
    }
}

impl PrintOptions {
    /// The document renderer options matching these settings.
    #[must_use]
    pub fn render_options(&self) -> ash_doc_ir::RenderOptions {
        ash_doc_ir::RenderOptions {
            indent_width: self.tab_size,
            use_tabs: !self.insert_spaces,
            max_width: self.max_width,
            newline: "\n".to_string(),
        }
    }

    pub(crate) fn flow_space(&self) -> &'static str {
        if self.insert_space_control_flow_keywords {
            " "
        } else {
            ""
        }
    }

    pub(crate) fn comma_doc(&self) -> ash_doc_ir::Doc {
        if self.insert_space_comma_delimiter {
            ash_doc_ir::Doc::concat([ash_doc_ir::Doc::text(","), ash_doc_ir::Doc::line()])
        } else {
            ash_doc_ir::Doc::concat([ash_doc_ir::Doc::text(","), ash_doc_ir::Doc::soft_line()])
        }
    }

    pub(crate) fn comma_text(&self) -> &'static str {
        if self.insert_space_comma_delimiter {
            ", "
        } else {
            ","
        }
    }

    pub(crate) fn type_colon_space(&self) -> &'static str {
        if self.insert_space_after_type_colon {
            " "
        } else {
            ""
        }
    }
}

/// The AS2 printer: options plus an optional trivia side table.
/// Without a table (or for unnumbered nodes) comments and blank
/// lines simply do not appear. The claimed-segment set tracks
/// trivia gaps already emitted during one document build (the
/// AS2 table shares a gap across same-start nodes); it resets at
/// the start of every [`doc_document`](Printer::doc_document).
pub struct Printer<'trivia> {
    pub options: PrintOptions,
    trivia: Option<&'trivia TriviaTable>,
    claimed: RefCell<HashSet<(usize, usize)>>,
}

impl<'trivia> Printer<'trivia> {
    /// Printer without trivia.
    #[must_use]
    pub fn new(options: PrintOptions) -> Self {
        Self {
            options,
            trivia: None,
            claimed: RefCell::new(HashSet::new()),
        }
    }

    /// Printer with a `NodeId`-keyed trivia side table (from
    /// [`TriviaTable::collect`] over the same parse as `document`).
    #[must_use]
    pub fn with_trivia(options: PrintOptions, trivia: &'trivia TriviaTable) -> Self {
        Self {
            options,
            trivia: Some(trivia),
            claimed: RefCell::new(HashSet::new()),
        }
    }

    /// The document for a whole compilation unit.
    #[must_use]
    pub fn doc_document(&self, document: &Document) -> ash_doc_ir::Doc {
        self.claimed.borrow_mut().clear();
        self.document_doc(document)
    }

    /// Render a whole compilation unit to source text.
    #[must_use]
    pub fn print_document(&self, document: &Document) -> String {
        ash_doc_ir::render(&self.doc_document(document), &self.options.render_options())
    }

    pub(crate) fn trivia_table(&self) -> Option<&'trivia TriviaTable> {
        self.trivia
    }

    pub(crate) fn is_claimed(&self, segment: &ash_as2::ast::TriviaSegment) -> bool {
        self.claimed
            .borrow()
            .contains(&(segment.span.start, segment.span.end))
    }

    pub(crate) fn claim(&self, segment: &ash_as2::ast::TriviaSegment) {
        self.claimed
            .borrow_mut()
            .insert((segment.span.start, segment.span.end));
    }
}

impl Default for Printer<'_> {
    fn default() -> Self {
        Self::new(PrintOptions::default())
    }
}

/// Print a document without trivia.
#[must_use]
pub fn print_document(document: &Document, options: &PrintOptions) -> String {
    Printer::new(options.clone()).print_document(document)
}

/// Print a document with its trivia side table.
#[must_use]
pub fn print_document_with_trivia(
    document: &Document,
    trivia: &TriviaTable,
    options: &PrintOptions,
) -> String {
    Printer::with_trivia(options.clone(), trivia).print_document(document)
}
