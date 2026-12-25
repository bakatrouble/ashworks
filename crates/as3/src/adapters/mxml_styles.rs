//! Inline `<fx:Style>` / `<mx:Style>` validation for MXML documents
//! (`StyleSheet.parse(mxmlPath, …)` semantics, split from `mxml.rs`
//! for the layout cap).

use super::embed;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{CompileError, ReportedCode, Source};

/// Validate inline `<fx:Style>` / `<mx:Style>` blocks with the
/// document-mode CSS check (`StyleSheet.parse(mxmlPath, …)` semantics).
/// `source=` blocks follow `SyntaxAnalyzer.analyze(StyleNode)`
/// (`SyntaxAnalyzer.java:107-148`): inline bodies warn
/// (`IgnoreEmbeddedStylesheet`), binding-expression sources are
/// compile-time errors, missing files log `StylesheetNotFound`, and
/// present files are parsed as standalone stylesheets.
/// Reference-fidelity errors abort the compile with pre-rendered blocks;
/// the returned warnings (source-ignore + external-file diagnostics)
/// ride unit diagnostics at the call site. Diagnostics render into
/// one document-ordered stream: on the error path the whole stream
/// is the abort body (the reference logs warnings inline with
/// errors); on success only the external-warning entries surface
/// (inline warning diagnostics keep their existing drop behavior).
#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "one arm per style-block shape, mirroring SyntaxAnalyzer.analyze(StyleNode)"
)]
pub(crate) fn check_mxml_styles(
    source: &Source,
    text: &str,
) -> (Vec<DiagnosticBlock>, Result<(), CompileError>) {
    use ash_css::CheckLevel;
    let path = embed::display_path(source);
    let file_lines: Vec<&str> = text.lines().collect();
    // `(surface_on_success, rendered block)` in document order.
    let mut rendered: Vec<(bool, DiagnosticBlock)> = Vec::new();
    let mut errors = 0usize;
    for block in style_blocks(text) {
        if let Some((src, src_line)) = &block.source {
            super::mxml_styles_external::check_external_style(
                source,
                &path,
                &file_lines,
                &block.inner,
                src,
                *src_line,
                &mut rendered,
                &mut errors,
            );
            continue;
        }
        let (style_text, tag_line) = (&block.inner, block.tag_line);
        // Style text starts mid-`tag_line` (right after `>`), so style
        // line L maps to file line `tag_line + L - 1`.
        let check =
            ash_css::check_stylesheet(style_text, true, i32::try_from(tag_line).unwrap_or(0) - 1);
        for diag in &check.diags {
            if diag.level == CheckLevel::Error {
                errors += 1;
            }
            rendered.push((
                false,
                if diag.sac {
                    embed::css_error_block_record(&path, &file_lines, diag)
                } else {
                    embed::generic_block_record(&path, &file_lines, diag)
                },
            ));
        }
        if check.parse_error {
            errors += 1;
            rendered.push((
                false,
                DiagnosticBlock::stylesheet_parse_error(
                    &path,
                    Some((
                        i32::try_from(tag_line).unwrap_or(i32::MAX),
                        file_lines
                            .get(tag_line.saturating_sub(1))
                            .copied()
                            .unwrap_or(""),
                    )),
                )
                .with_code(ReportedCode::Css),
            ));
        }
    }
    if errors > 0 {
        return super::mxml_styles_external::finish_styles(source, &rendered, errors);
    }
    // `PreLink` root-class background lookup: a `backgroundColor` that
    // stayed a quoted identifier string in the root element's `styleName`
    // class-selector block fails `Integer.decode`
    // (`Invalid background color: "…"` at the declaration).
    if let Some(style_name) = root_style_name(text) {
        for block in style_blocks(text) {
            if block.source.is_some() {
                continue;
            }
            let (style_text, tag_line) = (&block.inner, block.tag_line);
            let sheet = ash_css::parse_stylesheet(style_text);
            for rule in &sheet.rules {
                let ash_css::Rule::Style(style_rule) = rule else {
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
                        ash_css::CssValue::IdentQuoted(s) | ash_css::CssValue::Quoted(s) => {
                            Some(s.as_str())
                        }
                        _ => None,
                    };
                    if let Some(raw) = raw {
                        let line = tag_line + decl.line as usize - 1;
                        let diag = ash_css::CssDiag {
                            line: i32::try_from(line).unwrap_or(i32::MAX),
                            level: CheckLevel::Error,
                            sac: false,
                            message: format!("Invalid background color: {raw}"),
                        };
                        rendered.push((
                            false,
                            embed::generic_block_record(&path, &file_lines, &diag),
                        ));
                        errors += 1;
                    }
                }
            }
        }
    }
    super::mxml_styles_external::finish_styles(source, &rendered, errors)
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

/// One scraped `<fx:Style>`/`<mx:Style>` block: inner text, 1-based
/// tag line, and the `source=` value with the line of its attribute
/// name (`node.getLineNumber("source")`) when present.
struct StyleBlock {
    inner: String,
    tag_line: usize,
    source: Option<(String, usize)>,
}

/// Extract each style block. Blocks with a `source=` attribute keep
/// their (ignored) inner text and the source value/line for the
/// external-stylesheet arm; inline blocks carry `source: None`.
fn style_blocks(text: &str) -> Vec<StyleBlock> {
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
        let self_closing = tag.ends_with('/');
        let source = style_source_attr(tag).map(|(value, rel)| {
            let line = tag_line + tag[..rel].bytes().filter(|&b| b == b'\n').count();
            (value, line)
        });
        if self_closing {
            out.push(StyleBlock {
                inner: String::new(),
                tag_line,
                source,
            });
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
        out.push(StyleBlock {
            inner,
            tag_line,
            source,
        });
    }
    out
}

/// The `source="…"`/`source='…'` attribute of a style start tag:
/// `(value, byte offset of the attribute name within the tag)`.
/// Detection mirrors the previous `source=`/`source =` scrape rule
/// (whitespace before the name).
fn style_source_attr(tag: &str) -> Option<(String, usize)> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        if bytes[i..].starts_with(b"source")
            && i > 0
            && (bytes[i - 1] == b' ' || bytes[i - 1] == b'\t' || bytes[i - 1] == b'\n')
        {
            let mut j = i + 6;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let quote = bytes[j];
                    let start = j + 1;
                    if let Some(end_rel) = tag[start..].find(quote as char) {
                        return Some((tag[start..start + end_rel].to_string(), i));
                    }
                }
            }
        }
        i += 1;
    }
    None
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
