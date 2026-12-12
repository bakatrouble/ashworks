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
        let check = flex_css::check_stylesheet(
            &style_text,
            true,
            i32::try_from(tag_line).unwrap_or(0) - 1,
            &super::file_stem(&source.name),
        );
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
    Ok(())
}

/// Extract `(inner text, 1-based tag line)` for each inline style block.
/// Blocks with a `source=` attribute are external and skipped.
fn style_blocks(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut search = 0usize;
    while let Some(open) = find_style_open(&text[search..]) {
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
        let Some(close_rel) = text[inner_start..].find("</") else {
            break;
        };
        let inner = text[inner_start..inner_start + close_rel].to_string();
        search = inner_start + close_rel;
        out.push((inner, tag_line));
    }
    out
}

/// Offset of `<fx:Style` or `<mx:Style` (with or without attributes) in the
/// haystack, if any.
fn find_style_open(haystack: &str) -> Option<usize> {
    let fx = haystack.find("<fx:Style");
    let mx = haystack.find("<mx:Style");
    match (fx, mx) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}
