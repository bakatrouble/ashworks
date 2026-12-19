//! The AS3 formatter: a token-stream rewriter over the
//! lossless trivia layer (`trivia` module), gated on a successful
//! parse by `asc-frontend`. Rendering is the genco lowering
//! (`format_genco`); the pre-genco string writer was retired
//! in follow-up 5 (see `docs/workflow/formatter-linter.md` §8).
//!
//! What it normalizes (and only this — see
//! `docs/workflow/formatter-linter.md` for the gap list):
//!
//! - indentation of every line from `{`/`[`/`(` nesting depth
//!   (a line whose first token is a closer dedents one level);
//! - intra-line horizontal whitespace, via `spacing` (runs collapse
//!   to one space or none, never a merge hazard);
//! - blank lines, capped at [`FormatOptions::max_blank_lines`]
//!   (leading blank lines are dropped);
//! - line endings normalized to `\n` (inside block comments, XML
//!   literals, and string tokens the bytes are verbatim anyway);
//! - one final newline, if configured.
//!
//! What it never does: join or split lines (so every token keeps its
//! `newline_before` flag and ASI behaviour is unchanged), move a
//! comment to a different line, or alter any token's text. Comments
//! keep their line relationship: trailing comments stay trailing,
//! own-line comments stay on their own line, and multi-line block
//! comments and XML literals are emitted verbatim (their interior
//! lines are not reindented).

use crate::asformat::error::FormatError;
use asc_frontend::lexer::tokenize;
use asc_frontend::parser::parse;

/// Royale's `semicolons` formatter option
/// (`Semicolons.java`, default `INSERT` there and here).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Semicolons {
    /// Emit semicolons at grammar statement-end sites
    /// lacking an explicit one (Royale default).
    #[default]
    Insert,
    /// Preserve semicolons exactly as authored.
    Ignore,
    /// Strip every semicolon token (Royale REMOVE rule).
    Remove,
}

impl Semicolons {
    /// Parse the config/CLI spelling (case-insensitive,
    /// mirroring Royale's `valueOf(b.toUpperCase())`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("insert") {
            Some(Self::Insert)
        } else if name.eq_ignore_ascii_case("ignore") {
            Some(Self::Ignore)
        } else if name.eq_ignore_ascii_case("remove") {
            Some(Self::Remove)
        } else {
            None
        }
    }

    /// Royale's spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Ignore => "ignore",
            Self::Remove => "remove",
        }
    }
}

/// Formatting choices for the prototype. The names mirror Royale's
/// `asformat` options where the behaviour corresponds; defaults that
/// diverge from Royale's are flagged.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent Royale formatter switches, not a state machine"
)]
pub struct FormatOptions {
    /// Royale `insert-spaces` (default `false` there and here):
    /// indent with spaces instead of tabs.
    pub use_spaces: bool,
    /// Spaces per indent level when `use_spaces` is set (Royale
    /// `tab-size`, default 4). `0` is clamped to 1 when spaces are
    /// in use; ignored for tab indentation in this prototype.
    pub tab_size: usize,
    /// Maximum blank lines preserved between lines (Royale
    /// `max-preserve-new-lines`, default 2).
    pub max_blank_lines: usize,
    /// End the output with a final newline. Royale's
    /// `insert-final-new-line` defaults to `false`; the prototype
    /// defaults to `true` so `--check` has a stable canonical form.
    pub insert_final_newline: bool,
    /// Statement-terminator mode (Royale `semicolons`).
    pub semicolons: Semicolons,
    /// FU18 spacing option (Royale default `true`): space
    /// after `;` in for-headers (`for (i = 0; i < 3; …)`).
    pub insert_space_after_for_semicolon: bool,
    /// FU18 (Royale default `true`): space between a
    /// control-flow keyword and `(` (`if (x)`, `while (x)`).
    pub insert_space_after_control_flow_keywords: bool,
    /// FU18 (Royale default `false`): space between the
    /// `function` keyword and `(` for anonymous functions
    /// (`function ()` vs Royale-default `function()`).
    pub insert_space_after_anonymous_function_keyword: bool,
    /// FU18 (Royale default `true`): space after commas.
    pub insert_space_after_comma: bool,
    /// FU18 (Royale default `true`): in `<fx:Script>`
    /// CDATA, markers indent one level past the tag and
    /// content one more; `false` puts markers at tag level
    /// and content one past that.
    pub mxml_indent_cdata: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            use_spaces: false,
            tab_size: 4,
            max_blank_lines: 2,
            insert_final_newline: true,
            semicolons: Semicolons::Insert,
            insert_space_after_for_semicolon: true,
            insert_space_after_control_flow_keywords: true,
            insert_space_after_anonymous_function_keyword: false,
            insert_space_after_comma: true,
            mxml_indent_cdata: true,
        }
    }
}

/// Format one AS3 compilation unit. Fails with the first lex/parse
/// diagnostic when the input does not parse; never returns a partial
/// or guessed formatting.
///
/// Rendering goes through the genco lowering (`format_genco`),
/// the sole renderer since follow-up 5 retired the legacy string
/// writer. A genco render failure surfaces as
/// [`FormatError::Unsupported`] instead of falling back (the
/// corpus proof in `formatter-linter.md` §8 shows it unreachable
/// on parseable inputs).
pub fn format_source(src: &str, opts: &FormatOptions) -> Result<String, FormatError> {
    // Gate on the driver's single-error pipeline first: `parse`
    // maps lex diagnostics to `ParseError` (see
    // `parse_with_defines`), so a refusal here carries exactly the
    // diagnostic `parse()` returns. A successful parse implies the
    // strict tokenize below also succeeds.
    let program = parse(src)?;
    let toks = tokenize(src)?;
    // Semicolon modes reuse the linter's grammar-site
    // reconstruction (FU8/FU16): insertion offsets are
    // statement-end positions lacking an explicit `;`,
    // removal offsets are explicit `;` token starts at
    // those sites. IGNORE computes neither.
    let (insert_offsets, remove_offsets) = match opts.semicolons {
        Semicolons::Ignore => (Vec::new(), Vec::new()),
        Semicolons::Insert => {
            let (missing, _) = crate::asformat::lint_semis::semicolon_sites(&program, &toks, src);
            (missing, Vec::new())
        }
        Semicolons::Remove => {
            let (_, explicit) = crate::asformat::lint_semis::semicolon_sites(&program, &toks, src);
            (Vec::new(), explicit)
        }
    };
    crate::asformat::format_genco::render_genco(src, &toks, opts, &insert_offsets, &remove_offsets)
}

/// `true` when `src` is already formatted under `opts`.
pub fn is_formatted(src: &str, opts: &FormatOptions) -> Result<bool, FormatError> {
    Ok(format_source(src, opts)? == src)
}
