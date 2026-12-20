// SPDX-License-Identifier: LGPL-3.0-or-later
//! Renders genco-as3 token streams to text.

use genco::fmt;
use genco_lang_as3::{As3, FormatOptions, Tokens};

/// Renders AS2 tokens with genco-as2 defaults into a string.
#[must_use]
pub fn as2_tokens_to_string(tokens: &genco_lang_as2::Tokens) -> String {
    genco_lang_as2::FormatOptions::default()
        .format(tokens)
        .unwrap_or_else(|_| String::new())
}

/// Renders tokens with genco-as3 defaults into a string.
#[must_use]
pub fn tokens_to_string(tokens: &Tokens) -> String {
    FormatOptions::default()
        .format(tokens)
        .unwrap_or_else(|_| String::new())
}

struct LinePrefix<'a> {
    out: String,
    base: &'a str,
    at_line_start: bool,
}
impl core::fmt::Write for LinePrefix<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for part in s.split_inclusive('\n') {
            if self.at_line_start {
                if !part.starts_with('\n') {
                    self.out.push_str(self.base);
                }
                self.at_line_start = false;
            }
            self.out.push_str(part);
            if part.ends_with('\n') {
                self.at_line_start = true;
            }
        }
        Ok(())
    }
}

/// Renders tokens with genco-as3 defaults, prefixing a base
/// indentation to every line after the first (the old
/// pre-indented writer shape).
#[must_use]
pub fn tokens_to_string_indented(tokens: &Tokens, indent_level: usize) -> String {
    let base = "    ".repeat(indent_level);
    let fmt_config = fmt::Config::from_lang::<As3>();
    let mut sink = fmt::FmtWriter::new(LinePrefix {
        out: String::new(),
        base: &base,
        at_line_start: false,
    });
    let mut formatter = sink.as_formatter(&fmt_config);
    let options = FormatOptions::default();
    let result = tokens.format(&mut formatter, &options, &());
    debug_assert!(result.is_ok(), "genco formatting into String cannot fail");
    sink.into_inner().out
}
