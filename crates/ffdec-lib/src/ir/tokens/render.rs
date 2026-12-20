// SPDX-License-Identifier: LGPL-3.0-or-later
//! Streams genco-as3 tokens into a `GraphTextWriter`.

use genco::fmt;
use genco_lang_as3::{As3, FormatOptions, Tokens};

use crate::flash::helpers::graph_text_writer::GraphTextWriter;

use super::super::Body;
use super::super::names::PrintCtx;
use super::body_tokens;

struct GraphSink<'a> {
    writer: &'a mut GraphTextWriter,
    base_indent: String,
    at_line_start: bool,
}

impl core::fmt::Write for GraphSink<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for part in s.split_inclusive('\n') {
            if self.at_line_start {
                if !part.starts_with('\n') {
                    self.writer.append(&self.base_indent);
                }
                self.at_line_start = false;
            }
            self.writer.append(part);
            if part.ends_with('\n') {
                self.at_line_start = true;
            }
        }
        Ok(())
    }
}

/// Writes a token stream with genco-as3 defaults directly into
/// `writer` (no intermediate string). Genco indentation is
/// relative to the writer's current indentation level.
pub fn write_tokens(writer: &mut GraphTextWriter, tokens: &Tokens) {
    let base_indent = "    ".repeat(writer.get_indent());
    let fmt_config = fmt::Config::from_lang::<As3>();
    let sink = GraphSink {
        writer,
        base_indent,
        at_line_start: false,
    };
    let mut sink = fmt::FmtWriter::new(sink);
    let mut formatter = sink.as_formatter(&fmt_config);
    let options = FormatOptions::default();
    let result = tokens.format(&mut formatter, &options, &());
    debug_assert!(
        result.is_ok(),
        "genco formatting to GraphTextWriter cannot fail"
    );
}

/// Writes a converted body through the genco-as3 token printer.
pub fn write_body(writer: &mut GraphTextWriter, ctx: &PrintCtx, body: &Body) {
    write_tokens(writer, &body_tokens(ctx, body));
}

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
