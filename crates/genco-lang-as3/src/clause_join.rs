// SPDX-License-Identifier: LGPL-3.0-or-later
//! Clause-joining normalization for formatted output:
//! with `insert_new_line_else` off, a `catch`/`finally`/
//! `else` that starts a line right after a closing brace
//! is pulled onto the brace line (`} catch (...) {`),
//! matching the layout the statement items produce.
//! String literals and comments are respected: a break
//! that ends a line comment is never removed, and text
//! inside strings/comments is never rewritten.

/// Copies a quoted string starting at `index` (the opening
/// quote) into `out`; returns the index past the string.
fn copy_string(chars: &[char], mut index: usize, out: &mut String) -> usize {
    let quote = chars[index];
    out.push(quote);
    index += 1;
    while index < chars.len() {
        let inner = chars[index];
        out.push(inner);
        index += 1;
        if inner == '\\' {
            if index < chars.len() {
                out.push(chars[index]);
                index += 1;
            }
        } else if inner == quote {
            break;
        }
    }
    index
}

/// Copies a block comment starting at `index` (the `/`);
/// returns the index past it.
fn copy_block_comment(chars: &[char], mut index: usize, out: &mut String) -> usize {
    out.push_str("/*");
    index += 2;
    while index < chars.len() {
        let inner = chars[index];
        out.push(inner);
        index += 1;
        if inner == '*' && index < chars.len() && chars[index] == '/' {
            out.push('/');
            index += 1;
            break;
        }
    }
    index
}

/// The identifier word at `start`, if any.
fn word_at(chars: &[char], start: usize) -> (String, usize) {
    let mut end = start;
    while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
        end += 1;
    }
    (chars[start..end].iter().collect(), end)
}

/// Joins `}` lines with following clause keywords.
pub(crate) fn join_clause_lines(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    let mut last_significant = '\0';
    let mut ended_line_comment = false;
    while index < chars.len() {
        let c = chars[index];
        match c {
            '"' | '\'' => {
                index = copy_string(&chars, index, &mut out);
                last_significant = c;
                ended_line_comment = false;
            }
            '/' if index + 1 < chars.len() && chars[index + 1] == '/' => {
                while index < chars.len() && chars[index] != '\n' {
                    out.push(chars[index]);
                    index += 1;
                }
                ended_line_comment = true;
            }
            '/' if index + 1 < chars.len() && chars[index + 1] == '*' => {
                index = copy_block_comment(&chars, index, &mut out);
                ended_line_comment = false;
            }
            '\n' => {
                if !ended_line_comment && last_significant == '}' {
                    let mut lookahead = index + 1;
                    while lookahead < chars.len()
                        && matches!(chars[lookahead], '\n' | '\r' | ' ' | '\t')
                    {
                        lookahead += 1;
                    }
                    let (word, _) = word_at(&chars, lookahead);
                    if matches!(word.as_str(), "catch" | "finally" | "else") {
                        out.push(' ');
                        index = lookahead;
                        continue;
                    }
                }
                out.push('\n');
                last_significant = '\n';
                ended_line_comment = false;
                index += 1;
            }
            _ => {
                out.push(c);
                if !c.is_whitespace() {
                    last_significant = c;
                }
                ended_line_comment = false;
                index += 1;
            }
        }
    }
    out
}
