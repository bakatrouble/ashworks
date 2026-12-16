//! Inline `<fx:Style>` / `<mx:Style>` validation for MXML documents
//! (`StyleSheet.parse(mxmlPath, …)` semantics, split from `mxml.rs`
//! for the layout cap).

use super::embed;
use crate::{CompileError, Source};

/// Validate inline `<fx:Style>` / `<mx:Style>` blocks with the
/// document-mode CSS check (`StyleSheet.parse(mxmlPath, …)` semantics).
/// Reference-fidelity errors abort the compile with pre-rendered blocks.
pub(crate) fn check_mxml_styles(source: &Source, text: &str) -> Result<(), CompileError> {
    use flex_css::CheckLevel;
    let path = embed::display_path(source);
    let file_lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<String> = Vec::new();
    let mut errors = 0usize;
    for (style_text, tag_line) in style_blocks(text) {
        // Style text starts mid-`tag_line` (right after `>`), so style
        // line L maps to file line `tag_line + L - 1`.
        let check =
            flex_css::check_stylesheet(&style_text, true, i32::try_from(tag_line).unwrap_or(0) - 1);
        for diag in &check.diags {
            if diag.level == CheckLevel::Error {
                errors += 1;
            }
            blocks.push(if diag.sac {
                embed::css_error_block(&path, &file_lines, diag)
            } else {
                embed::generic_block(&path, &file_lines, diag)
            });
        }
        if check.parse_error {
            errors += 1;
            blocks.push(super::report::stylesheet_parse_error(
                &path,
                Some((
                    i32::try_from(tag_line).unwrap_or(i32::MAX),
                    file_lines
                        .get(tag_line.saturating_sub(1))
                        .copied()
                        .unwrap_or(""),
                )),
            ));
        }
    }
    if errors > 0 {
        return Err(embed::css_diagnostics_error(source, &blocks, errors));
    }
    // `PreLink` root-class background lookup: a `backgroundColor` that
    // stayed a quoted identifier string in the root element's `styleName`
    // class-selector block fails `Integer.decode`
    // (`Invalid background color: "…"` at the declaration).
    if let Some(style_name) = root_style_name(text) {
        for (style_text, tag_line) in style_blocks(text) {
            let sheet = flex_css::parse_stylesheet(&style_text);
            for rule in &sheet.rules {
                let flex_css::Rule::Style(style_rule) = rule else {
                    continue;
                };
                if !style_rule
                    .selectors
                    .iter()
                    .any(|s| has_class_condition(&s.raw, &style_name))
                {
                    continue;
                }
                for decl in &style_rule.declarations {
                    if decl.name != "backgroundColor" {
                        continue;
                    }
                    let raw = match &decl.value {
                        flex_css::CssValue::IdentQuoted(s) | flex_css::CssValue::Quoted(s) => {
                            Some(s.as_str())
                        }
                        _ => None,
                    };
                    if let Some(raw) = raw {
                        let line = tag_line + decl.line as usize - 1;
                        let diag = flex_css::CssDiag {
                            line: i32::try_from(line).unwrap_or(i32::MAX),
                            level: flex_css::CheckLevel::Error,
                            sac: false,
                            message: format!("Invalid background color: {raw}"),
                        };
                        blocks.push(embed::generic_block(&path, &file_lines, &diag));
                        errors += 1;
                    }
                }
            }
        }
    }
    if errors > 0 {
        return Err(embed::css_diagnostics_error(source, &blocks, errors));
    }
    Ok(())
}

/// The root element's `styleName="…"` value (single or double quotes).
fn root_style_name(text: &str) -> Option<String> {
    let mut rest = text;
    loop {
        let open = rest.find('<')?;
        rest = &rest[open..];
        if rest.starts_with("<?") || rest.starts_with("<!") {
            let end = rest.find('>')?;
            rest = &rest[end + 1..];
            continue;
        }
        let tag_end = rest.find('>')?;
        let tag = &rest[..tag_end];
        for attr in ["styleName=\"", "styleName='"] {
            if let Some(at) = tag.find(attr) {
                let value = &tag[at + attr.len()..];
                let quote = attr.chars().last().unwrap_or('"');
                let end = value.find(quote)?;
                return Some(value[..end].to_string());
            }
        }
        return None;
    }
}

/// `.name` class condition present in a raw selector (`.myRoot`,
/// `mx|Application.myRoot`, `.myRoot:hover`, list entries).
fn has_class_condition(selector: &str, name: &str) -> bool {
    let needle = format!(".{name}");
    let mut search = selector;
    while let Some(at) = search.find(&needle) {
        let tail = &search[at + needle.len()..];
        let after_ok = tail
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        if after_ok {
            return true;
        }
        search = &search[at + 1..];
    }
    false
}

/// Extract `(inner text, 1-based tag line)` for each inline style block.
/// Blocks with a `source=` attribute are external and skipped.
fn style_blocks(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut search = 0usize;
    while let Some((open, close_tag)) = find_style_open(&text[search..]) {
        let abs_open = search + open;
        let tag_line = text[..abs_open].bytes().filter(|&b| b == b'\n').count() + 1;
        let after = &text[abs_open..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end];
        search = abs_open + tag_end + 1;
        if tag.contains("source=") || tag.contains("source =") {
            continue;
        }
        let inner_start = search;
        // Matching close tag only: a stray `</…>` inside the CSS
        // (comment/string payload) must not truncate the block.
        let Some(close_rel) = find_style_close(&text[inner_start..], close_tag) else {
            break;
        };
        let inner = text[inner_start..inner_start + close_rel].to_string();
        search = inner_start + close_rel;
        out.push((inner, tag_line));
    }
    out
}

/// Offset of the matching `</fx:Style`/`</mx:Style` end tag in `text`,
/// requiring a tag-name boundary after the prefix.
fn find_style_close(text: &str, close_tag: &str) -> Option<usize> {
    let mut search = text;
    let mut base = 0usize;
    while let Some(rel) = search.find(close_tag) {
        let after = &search[rel + close_tag.len()..];
        let boundary = after
            .chars()
            .next()
            .is_none_or(|c| c == '>' || c.is_whitespace());
        if boundary {
            return Some(base + rel);
        }
        let next = rel + close_tag.len();
        base += next;
        search = &search[next..];
    }
    None
}

/// Offset of `<fx:Style` or `<mx:Style` (with or without attributes) in the
/// haystack, if any, with its matching close-tag prefix.
fn find_style_open(haystack: &str) -> Option<(usize, &'static str)> {
    let fx = haystack.find("<fx:Style");
    let mx = haystack.find("<mx:Style");
    match (fx, mx) {
        (Some(a), Some(b)) => {
            if a <= b {
                Some((a, "</fx:Style"))
            } else {
                Some((b, "</mx:Style"))
            }
        }
        (Some(a), None) => Some((a, "</fx:Style")),
        (None, Some(b)) => Some((b, "</mx:Style")),
        (None, None) => None,
    }
}
