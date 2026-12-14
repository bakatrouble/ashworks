//! `fx:Style` rule parsing (`StylesContainer.processStyleSheet`
//! parity for inline style blocks).

use crate::dom::Tag;

use super::super::font_embed::{FontEmbed, font_face_embed};
use super::super::manifest::component_class;

/// One advanced style declaration for `_StylesInit`
/// (`ImplementationGenerator.generateStylesInitFunction`,
/// ImplementationGenerator.java:2799-2938): the ancestor chain
/// (outermost first), the qualified selector text, and the
/// declaration blocks (media list, properties, effect styles).
pub(crate) struct StyleRule {
    pub(crate) chain: Vec<flex_css::r#gen::SelectorNodeIr>,
    pub(crate) selector_text: String,
    pub(crate) blocks: Vec<flex_css::r#gen::DeclBlockIr>,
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

/// Parse `fx:Style` content into `_StylesInit` rules plus
/// `@font-face` embeds. Rules go through the `flex-css` pipeline
/// Java shares with stylesheet compilation (`StyleModule.extractStyles`
/// subject bucketing, `StyleDef` advanced declarations); type
/// selectors qualify through the document/SWC component tables
/// (`NameMappings.resolveClassName` parity for the built-in
/// manifests). `@font-face` embeds keep the text-scan extraction
/// (line attribution against the document text).
pub(crate) fn parse_style_rules(
    text: &str,
    prefix_ns: &[(String, String)],
    first_line: u32,
    embed_base: Option<&str>,
) -> Result<(Vec<StyleRule>, Vec<FontEmbed>), super::super::GenError> {
    let font_embeds = collect_font_embeds(text, first_line, embed_base);
    let mut sheet = flex_css::parse_stylesheet(text);
    // Document prefixes the sheet did not declare seed resolution
    // (gen-level fallback; the driver rejects undeclared prefixes
    // before generation, matching the reference pipeline).
    for (prefix, uri) in prefix_ns {
        if !sheet
            .namespaces
            .iter()
            .any(|decl| decl.prefix.as_deref() == Some(prefix.as_str()))
        {
            sheet.namespaces.push(flex_css::model::NamespaceDecl {
                prefix: Some(prefix.clone()),
                uri: uri.clone(),
                line: 0,
            });
        }
    }
    let resolve = |uri: &str, name: &str| {
        component_class(&Tag {
            prefix: String::new(),
            local: name.to_string(),
            namespace: uri.to_string(),
            line: 0,
            col: 0,
        })
    };
    flex_css::r#gen::qualify_sheet(&mut sheet, &resolve);
    let defs = flex_css::r#gen::build_style_defs(&sheet, true);
    let mut rules = Vec::new();
    for def in &defs {
        for decl in &def.declarations {
            rules.push(StyleRule {
                chain: decl.chain.clone(),
                selector_text: decl.selector_text.clone(),
                blocks: decl.blocks.clone(),
            });
        }
    }
    Ok((rules, font_embeds))
}

/// `@font-face` embed extraction over the raw style text (document
/// line attribution preserved from the original text scan).
fn collect_font_embeds(text: &str, first_line: u32, embed_base: Option<&str>) -> Vec<FontEmbed> {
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
    let mut font_embeds = Vec::new();
    for chunk in bare.split('}') {
        let chunk = chunk.trim();
        let Some((sel, decls)) = chunk.split_once('{') else {
            continue;
        };
        if sel.trim() != "@font-face" {
            continue;
        }
        let line = font_lines.get(font_line_idx).copied().unwrap_or(first_line);
        font_line_idx += 1;
        if let Some(embed) = font_face_embed(decls.trim(), line, embed_base)
            && !font_embeds.iter().any(|e: &FontEmbed| e.prop == embed.prop)
        {
            font_embeds.push(embed);
        }
    }
    font_embeds
}
