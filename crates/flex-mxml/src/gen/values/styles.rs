//! `fx:Style` rule parsing (split from `values` for the layout cap).

use crate::dom::Tag;

use super::super::GenError;
use super::super::font_embed::{FontEmbed, font_face_embed};
use super::super::manifest::component_class;

/// One `selector { prop: value; … }` rule with the selector resolved to
/// the dotted form `CSSSelector` takes (`s|Button` →
//  `spark.components.Button`, via the document's prefix map).
pub(crate) struct StyleRule {
    pub(crate) selector: String,
    pub(crate) declarations: Vec<(String, String)>,
}

/// Collect `@namespace PREFIX "uri";` declarations from a style block.
/// These are authoritative for CSS prefix resolution and seed the map
/// that `@namespace`-less `prefix|Type` selectors fall back to the
/// document's element prefixes for.
pub(crate) fn style_namespaces(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for stmt in text.split(';') {
        let t = stmt.trim();
        if let Some(rest) = t.strip_prefix("@namespace") {
            let rest = rest.trim();
            let (prefix, uri) = match rest.split_once(char::is_whitespace) {
                Some((p, u)) => (p.trim(), u.trim()),
                None => continue,
            };
            let uri = uri.trim_matches('"').trim_matches('\'');
            if !prefix.is_empty() && !uri.is_empty() {
                out.push((prefix.to_string(), uri.to_string()));
            }
        }
    }
    out
}

/// Parse `selector { k: v; … }` rules out of an inline style block.
/// `@namespace` lines are consumed, not parsed as rules. Anything the
/// subset cannot resolve (a `prefix|Type` whose prefix is bound neither
/// in CSS nor on any document element) fails loudly — never guessed.
pub(crate) fn parse_style_rules(
    text: &str,
    prefix_ns: &[(String, String)],
    first_line: u32,
    embed_base: Option<&str>,
) -> Result<(Vec<StyleRule>, Vec<FontEmbed>), GenError> {
    // Absolute line of each `@font-face` token in the original text
    // (the `@namespace` stripping below shifts offsets, so lines are
    // precomputed here in document order).
    let font_lines: Vec<u32> = text
        .match_indices("@font-face")
        .map(|(pos, _)| {
            let newlines = u32::try_from(text[..pos].matches('\n').count()).unwrap_or(u32::MAX);
            first_line + newlines
        })
        .collect();
    let mut font_line_idx = 0usize;
    // Strip `@namespace …;` statements first: they share chunks with
    // real rules (no `}` of their own) and must not swallow them.
    let mut bare = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("@namespace") {
        bare.push_str(&rest[..i]);
        let after = &rest[i + "@namespace".len()..];
        if let Some(semi) = after.find(';') {
            rest = &after[semi + 1..];
        } else {
            rest = "";
            break;
        }
    }
    bare.push_str(rest);
    let mut rules = Vec::new();
    let mut font_embeds = Vec::new();
    for chunk in bare.split('}') {
        let chunk = chunk.trim();
        if chunk.is_empty() {
            continue;
        }
        let (sel, decls) = match chunk.split_once('{') {
            Some((s, d)) => (s.trim(), d.trim()),
            None => {
                return Err(GenError::Unsupported {
                    element: chunk.to_string(),
                    production: "parseStyle",
                });
            }
        };
        if sel == "@font-face" {
            let line = font_lines.get(font_line_idx).copied().unwrap_or(first_line);
            font_line_idx += 1;
            if let Some(embed) = font_face_embed(decls, line, embed_base)
                && !font_embeds.iter().any(|e: &FontEmbed| e.prop == embed.prop)
            {
                font_embeds.push(embed);
            }
            continue;
        }
        if sel.is_empty() {
            continue;
        }
        let selector = resolve_style_selector(sel, prefix_ns)?;
        let mut declarations = Vec::new();
        for decl in decls.split(';') {
            let decl = decl.trim();
            if decl.is_empty() {
                continue;
            }
            match decl.split_once(':') {
                Some((k, v)) => {
                    declarations.push((
                        super::super::style_values::dehyphenize(k.trim()),
                        super::super::style_values::style_value_expr(v.trim()),
                    ));
                }
                None => {
                    return Err(GenError::Unsupported {
                        element: decl.to_string(),
                        production: "parseStyle",
                    });
                }
            }
        }
        rules.push(StyleRule {
            selector,
            declarations,
        });
    }
    Ok((rules, font_embeds))
}

/// `s|Button` → dotted component class via the prefix map (`s` bound on
/// any document element or by `@namespace`); class/global selectors
/// (`…`, `*`, bare `Button`) pass through for `CSSSelector` to interpret.
fn resolve_style_selector(sel: &str, prefix_ns: &[(String, String)]) -> Result<String, GenError> {
    let sel = sel.trim();
    if let Some((prefix, local)) = sel.split_once('|') {
        let uri = prefix_ns
            .iter()
            .find(|(p, _)| p == prefix)
            .map_or_default(|(_, u)| u.clone());
        if uri.is_empty() {
            return Err(GenError::Unsupported {
                element: sel.to_string(),
                production: "parseStyle",
            });
        }
        let tag = Tag {
            prefix: prefix.to_string(),
            local: local.trim().to_string(),
            namespace: uri,
            line: 0,
            col: 0,
        };
        if let Some(class) = component_class(&tag) {
            return Ok(class);
        }
        return Err(GenError::Unsupported {
            element: sel.to_string(),
            production: "parseStyle",
        });
    }
    Ok(sel.to_string())
}
