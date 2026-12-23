// SPDX-License-Identifier: Apache-2.0
//! `@PCode { … }` block conversion: raw listing text
//! into structured `genco-lang-avmasm` lines (split
//! from `simple` for the layout limit).

/// Split a listing line at the first `;` outside a
/// double-quoted string.
fn split_comment(line: &str) -> (&str, Option<&str>) {
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if in_str && ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            in_str = !in_str;
        } else if ch == ';' && !in_str {
            return (&line[..i], Some(&line[i + 1..]));
        }
    }
    (line, None)
}

/// Split an operand list on top-level commas (or on
/// whitespace when comma-free) into verbatim raw
/// operands.
fn split_operands(text: &str) -> Vec<genco_lang_avmasm::Operand> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_str = false;
    let mut escaped = false;
    let mut depth = 0i32;
    let mut has_comma = false;
    for ch in text.chars() {
        if escaped {
            escaped = false;
            current.push(ch);
        } else if in_str && ch == '\\' {
            escaped = true;
            current.push(ch);
        } else if ch == '"' {
            in_str = !in_str;
            current.push(ch);
        } else if !in_str && matches!(ch, '[' | '(' | '{') {
            depth += 1;
            current.push(ch);
        } else if !in_str && matches!(ch, ']' | ')' | '}') {
            depth -= 1;
            current.push(ch);
        } else if !in_str && depth == 0 && ch == ',' {
            has_comma = true;
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    parts.push(current);
    if has_comma {
        parts
            .into_iter()
            .map(|part| part.trim().to_string())
            .filter(|part| !part.is_empty())
            .map(genco_lang_avmasm::Operand::Raw)
            .collect()
    } else {
        text.split_whitespace()
            .map(|part| genco_lang_avmasm::Operand::Raw(part.to_string()))
            .collect()
    }
}

/// Convert an `@PCode` block's raw text into structured
/// listing lines (the shared `genco-lang-avmasm` model):
/// blank lines drop, `label:` prefixes ride inline or
/// standalone, `;` comments split outside strings,
/// operands split on top-level commas (or whitespace
/// when comma-free) and ride as verbatim `Raw` operands.
pub(crate) fn parse_pcode_lines(raw: &str) -> Vec<genco_lang_avmasm::Line> {
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix(';') {
            lines.push(genco_lang_avmasm::Line::Comment(
                genco_lang_avmasm::CommentItem::new(comment),
            ));
            continue;
        }
        let (code, comment) = split_comment(line);
        let code = code.trim();
        if code.is_empty() {
            if let Some(comment) = comment {
                lines.push(genco_lang_avmasm::Line::Comment(
                    genco_lang_avmasm::CommentItem::new(comment),
                ));
            }
            continue;
        }
        let (label, rest) = match code.split_once(':') {
            Some((head, rest))
                if !head.is_empty()
                    && head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !rest.starts_with(':') =>
            {
                (Some(format!("{head}:")), rest.trim())
            }
            _ => (None, code),
        };
        if rest.is_empty() {
            if let Some(label) = label {
                lines.push(genco_lang_avmasm::Line::Label(
                    genco_lang_avmasm::LabelItem::new(&label),
                ));
            }
            continue;
        }
        let (name, operands_text) = match rest.split_once(char::is_whitespace) {
            Some((name, operands)) => (name, operands.trim()),
            None => (rest, ""),
        };
        let mut item = genco_lang_avmasm::InstructionItem::new(name, split_operands(operands_text));
        if let Some(label) = label {
            item = item.with_label(genco_lang_avmasm::LabelItem::new(&label));
        }
        if let Some(comment) = comment {
            item = item.with_comment(comment);
        }
        lines.push(genco_lang_avmasm::Line::Instruction(item));
    }
    lines
}
