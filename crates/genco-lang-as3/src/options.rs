//! Formatting options modeled after Apache Royale's formatter configuration.
//!
//! Option names map to Royale's `asformat` configuration fields. Code
//! generation defaults to four-space indentation and braces on the header
//! line; other defaults follow Royale. CLI-only options (input selection and
//! config-file loading) are not part of code-generation configuration.

use genco::fmt;

/// Royale's `semicolons` option.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Semicolons {
    /// Emit statement and declaration semicolons.
    #[default]
    Insert,
    /// Keep the generator's normal semicolons.
    Ignore,
    /// Omit optional semicolons. Some generated statements can rely on ASI.
    Remove,
}

/// Formatting options passed as Genco's language `Config`.
///
/// Defaults produce four-space indentation with opening braces on the same
/// line as their header and `else`/`catch`/`finally` on the same line as the
/// closing brace. The remaining defaults follow Royale where they apply to
/// generated code.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "public option fields mirror Apache Royale's boolean formatter settings"
)]
pub struct FormatOptions {
    /// Indent with spaces instead of tabs (Royale `insert-spaces`; default true here, false in Royale).
    pub insert_spaces: bool,
    /// Spaces per indentation level (Royale `tab-size`, default 4).
    pub tab_size: usize,
    /// Put the opening brace on a new line (Royale `open-brace-new-line`; default false here, true in Royale).
    pub open_brace_new_line: bool,
    /// Put `else`, `catch` and `finally` on a new line (Royale `insert-new-line-else`; default false here, true in Royale).
    pub insert_new_line_else: bool,
    /// Put a space after semicolons in `for` headers
    /// (Royale `insert-space-for-loop-semicolon`, default true).
    pub insert_space_for_loop_semicolon: bool,
    /// Put a space between control-flow keywords and `(`
    /// (Royale `insert-space-control-flow-keywords`, default true).
    pub insert_space_control_flow_keywords: bool,
    /// Put a space after `function` for anonymous functions
    /// (Royale `insert-space-anonymous-function-keyword`, default false).
    pub insert_space_anonymous_function_keyword: bool,
    /// Put spaces around symbolic binary operators
    /// (Royale `insert-space-binary-operators`, default true).
    pub insert_space_binary_operators: bool,
    /// Put a space after commas (Royale `insert-space-comma-delimiter`, default true).
    pub insert_space_comma_delimiter: bool,
    /// Put a space after `:` in type annotations such as `var a: Type`
    /// (default false).
    pub insert_space_after_type_colon: bool,
    /// Put a space between metadata attributes
    /// (Royale `insert-space-meta-attributes`, default true). The current
    /// single-tag `metadata` item places its tag on its own line.
    pub insert_space_meta_attributes: bool,
    /// Start line comments with `// ` instead of `//`
    /// (Royale `insert-space-line-comment`, default true).
    pub insert_space_line_comment: bool,
    /// Collapse empty blocks (Royale `collapse-empty-blocks`, default false).
    pub collapse_empty_blocks: bool,
    /// Indent package contents (Royale `indent-package-contents`, default true).
    pub indent_package_contents: bool,
    /// Indent switch clause bodies (Royale `indent-switch-contents`, default true).
    pub indent_switch_contents: bool,
    /// Maximum preserved line breaks (Royale `max-preserve-new-lines`, default 2).
    /// Generated source does not preserve existing line breaks.
    pub max_preserve_new_lines: usize,
    /// Semicolon handling (Royale `semicolons`, default `insert`).
    pub semicolons: Semicolons,
    /// End file output with a newline (Royale `insert-final-new-line`;
    /// default true here, false in Royale). Genco's stock `to_file_string`
    /// always emits a trailing newline; use [`FormatOptions::format_file`] to
    /// honor this option.
    pub insert_final_new_line: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            insert_spaces: true,
            tab_size: 4,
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
            semicolons: Semicolons::Insert,
            insert_final_new_line: true,
        }
    }
}

impl FormatOptions {
    /// Genco formatter configuration matching `insert-spaces` and `tab-size`.
    #[must_use]
    pub fn genco_fmt_config(&self) -> fmt::Config {
        let indentation = if self.insert_spaces {
            fmt::Indentation::Space(self.tab_size.max(1))
        } else {
            fmt::Indentation::Tab
        };
        fmt::Config::from_lang::<crate::As3>().with_indentation(indentation)
    }

    /// Format tokens with these options, without file preamble or trailing line.
    pub fn format(&self, tokens: &crate::Tokens) -> fmt::Result<String> {
        let fmt = self.genco_fmt_config();
        let mut writer = fmt::FmtWriter::new(String::new());
        {
            let mut formatter = writer.as_formatter(&fmt);
            tokens.format(&mut formatter, self, &())?;
        }
        let output = writer.into_inner();
        // Quote templates lay clauses out over source rows;
        // the formatter (not the item) owns the `} catch`
        // joining, mirroring the item-level clause separator.
        if self.insert_new_line_else {
            Ok(output)
        } else {
            Ok(crate::clause_join::join_clause_lines(&output))
        }
    }

    /// Format tokens as a file, honoring `insert-final-new-line`.
    pub fn format_file(&self, tokens: &crate::Tokens) -> fmt::Result<String> {
        let mut output = self.format(tokens)?;
        if self.insert_final_new_line && !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        Ok(output)
    }

    pub(crate) fn comma(&self) -> &'static str {
        if self.insert_space_comma_delimiter {
            ", "
        } else {
            ","
        }
    }

    pub(crate) fn semicolon(&self) -> &'static str {
        match self.semicolons {
            Semicolons::Remove => "",
            Semicolons::Insert | Semicolons::Ignore => ";",
        }
    }

    pub(crate) fn flow_space(&self) -> &'static str {
        if self.insert_space_control_flow_keywords {
            " "
        } else {
            ""
        }
    }

    pub(crate) fn line_comment_prefix(&self) -> &'static str {
        if self.insert_space_line_comment {
            "// "
        } else {
            "//"
        }
    }
}
