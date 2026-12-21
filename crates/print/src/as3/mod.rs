//! `ash-as3-print`: the AS3 AST printer — `asc-parser` trees to
//! source text through the shared [`ash_doc_ir`] document IR.
//!
//! The printer is canonical where the AST has already forgotten
//! the source spelling: strings always use double quotes with one
//! escape rule, statements always end with `;`, and parentheses
//! come from the AST `Paren` nodes (the printer never invents
//! precedence parentheses — tree shapes from the parser reparse
//! identically because the parser's own precedence rebuilds them,
//! and synthesized trees wrap sub-expressions in `Paren` when
//! they need grouping). Comments and blank lines come from the
//! `NodeId`-keyed [`TriviaTable`] side table produced by
//! `parse_with_trivia`; synthesized (unnumbered) nodes have no
//! trivia. Parser desugarings (bare `void`, array elisions,
//! `CONFIG::` folds) are one-way: the printed form is the folded
//! tree, which reparses to the same tree.
//!
//! ```
//! use ash_asc_parser::parser::parse;
//! use ash_print::as3::{PrintOptions, print_program};
//!
//! let program = parse("var x:int=1;").unwrap();
//! assert_eq!(
//!     print_program(&program, &PrintOptions::default()),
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
mod xml;

use ash_asc_parser::ast::Program;
use ash_asc_parser::trivia::TriviaTable;

/// Print options, mirroring the relevant `genco-lang-as3`
/// `FormatOptions` knobs (Royale `asformat` spellings). Semicolons
/// are not an option: the printer always emits `;`. Quote style is
/// not an option either: strings are always double-quoted.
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
    /// tokens (`a- -b`, `a / /re/`), and word operators (`in`,
    /// `as`, `is`, `instanceof`) are always spaced.
    pub insert_space_binary_operators: bool,
    /// Space after commas (default true).
    pub insert_space_comma_delimiter: bool,
    /// Space after `:` in type annotations (default true).
    pub insert_space_after_type_colon: bool,
    /// Each metadata tag on its own line (default true); when
    /// false, tags sit space-separated on the definition line.
    pub insert_space_meta_attributes: bool,
    /// Line comments start with `// ` (default true).
    pub insert_space_line_comment: bool,
    /// Collapse empty blocks to `{}` (default false).
    pub collapse_empty_blocks: bool,
    /// Indent package contents one level (default true).
    pub indent_package_contents: bool,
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
            insert_space_meta_attributes: true,
            insert_space_line_comment: true,
            collapse_empty_blocks: false,
            indent_package_contents: true,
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

/// The AS3 printer: options plus an optional trivia side table.
/// Without a table (or for unnumbered nodes) comments and blank
/// lines simply do not appear.
pub struct Printer<'trivia> {
    pub options: PrintOptions,
    trivia: Option<&'trivia TriviaTable>,
}

impl<'trivia> Printer<'trivia> {
    /// Printer without trivia.
    #[must_use]
    pub fn new(options: PrintOptions) -> Self {
        Self {
            options,
            trivia: None,
        }
    }

    /// Printer with a `NodeId`-keyed trivia side table (from
    /// `parse_with_trivia` on the same parse as `program`).
    #[must_use]
    pub fn with_trivia(options: PrintOptions, trivia: &'trivia TriviaTable) -> Self {
        Self {
            options,
            trivia: Some(trivia),
        }
    }

    /// The document for a whole compilation unit.
    #[must_use]
    pub fn doc_program(&self, program: &Program) -> ash_doc_ir::Doc {
        self.program_doc(program)
    }

    /// Render a whole compilation unit to source text.
    #[must_use]
    pub fn print_program(&self, program: &Program) -> String {
        ash_doc_ir::render(&self.doc_program(program), &self.options.render_options())
    }
}

impl Default for Printer<'_> {
    fn default() -> Self {
        Self::new(PrintOptions::default())
    }
}

/// Print a program without trivia.
#[must_use]
pub fn print_program(program: &Program, options: &PrintOptions) -> String {
    Printer::new(options.clone()).print_program(program)
}

/// Print a program with its trivia side table.
#[must_use]
pub fn print_program_with_trivia(
    program: &Program,
    trivia: &TriviaTable,
    options: &PrintOptions,
) -> String {
    Printer::with_trivia(options.clone(), trivia).print_program(program)
}
