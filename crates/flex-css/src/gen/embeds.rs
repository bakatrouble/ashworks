//! `ClassReference` imports and `Embed` collection (`AtEmbed` parity).

use crate::model::{FontSource, Rule, StyleSheet};

use super::ir::{dehyphenize, EmbedIr, ImportIr, StyleDefIr};

/// Collect `ClassReference("…")` imports across defs, first-seen order,
/// skipping `ClassReference(null)` (mirrors `StyleDef.extractImports`).
#[must_use]
pub fn collect_imports(defs: &[StyleDefIr]) -> Vec<ImportIr> {
    let mut imports = Vec::new();
    let mut push_value = |value: &str, line: u32| {
        if let Some(path) = class_reference_path(value) {
            if !imports.iter().any(|import: &ImportIr| import.path == path) {
                imports.push(ImportIr { path, line });
            }
        }
    };
    for def in defs {
        for decl in &def.declarations {
            for block in &decl.blocks {
                for prop in &block.props {
                    push_value(&prop.value, prop.line);
                }
            }
        }
        for prop in &def.styles {
            push_value(&prop.value, prop.line);
        }
    }
    imports
}

fn class_reference_path(value: &str) -> Option<String> {
    // Bare class expression (`push_prop` renders `ClassReference(x)` as `x`).
    let is_class_expr = value.contains('.')
        && value.starts_with(|c: char| c.is_ascii_alphabetic())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
    if is_class_expr {
        return Some(value.to_string());
    }
    let inner = value
        .strip_prefix("ClassReference(")
        .and_then(|rest| rest.strip_suffix(')'))?;
    let path = unquote(inner.trim()).to_string();
    if path == "null" || path.is_empty() {
        None
    } else {
        Some(path)
    }
}

/// Collect `Embed(…)` values across defs, first-seen order; identical values
/// share one entry (mirrors `AtEmbed` prop-name equality on equal payloads).
#[must_use]
pub fn collect_embeds(defs: &[StyleDefIr]) -> Vec<EmbedIr> {
    let mut embeds = Vec::new();
    for def in defs {
        for decl in &def.declarations {
            for block in &decl.blocks {
                for prop in &block.props {
                    push_embed_value(&mut embeds, &prop.value, prop.line);
                }
            }
        }
        for prop in &def.styles {
            push_embed_value(&mut embeds, &prop.value, prop.line);
        }
    }
    embeds
}

fn push_embed_value(embeds: &mut Vec<EmbedIr>, value: &str, line: u32) {
    if !value.starts_with("Embed(") {
        return;
    }
    let args = embed_args(value);
    if embeds
        .iter()
        .any(|embed| embed_attrs_key(&embed.attrs) == embed_attrs_key(&args))
    {
        return;
    }
    let prop_name = format!("_embed_css_{}", embeds.len());
    embeds.push(EmbedIr {
        prop_name,
        attrs: args,
        is_string: false,
        line,
    });
}

fn embed_attrs_key(attrs: &[(String, String)]) -> String {
    attrs
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Split `Embed(…)` into ordered `(key, unquoted-value)` pairs. Named
/// args use `=` (spaces optional); a leading positional arg is the
/// source, an optional second positional is the symbol (mirrors
/// `AtEmbed.createEmbedNode` positional handling).
fn embed_args(value: &str) -> Vec<(String, String)> {
    let inner = value
        .strip_prefix("Embed(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or("");
    let mut out = Vec::new();
    let mut positional = 0usize;
    for arg in split_top_level(inner, ',') {
        if let Some((key, val)) = arg.split_once('=') {
            out.push((key.trim().to_string(), unquote(val.trim()).to_string()));
        } else {
            positional += 1;
            let key = if positional == 1 { "source" } else { "symbol" };
            out.push((key.to_string(), unquote(arg.trim()).to_string()));
        }
    }
    out
}

fn split_top_level(text: &str, delim: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (index, char) in text.char_indices() {
        if let Some(open) = quote {
            if char == open {
                quote = None;
            }
            continue;
        }
        match char {
            '"' | '\'' => quote = Some(char),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if char == delim && depth == 0 => {
                parts.push(text[start..index].trim().to_string());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim().to_string());
    parts.retain(|part| !part.is_empty());
    parts
}

fn unquote(text: &str) -> &str {
    let bytes = text.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

/// One `@font-face` rule's `[Embed(…)]` (`StyleModule.addFontFaceRule`
/// parity: `_embed__font_{family}_{bold|medium}_{italic|normal}`).
#[must_use]
pub fn font_face_embeds(sheet: &StyleSheet) -> Vec<EmbedIr> {
    let mut embeds = Vec::new();
    for rule in &sheet.rules {
        let Rule::FontFace(face) = rule else {
            continue;
        };
        let family = face.family.as_deref().unwrap_or("default");
        let prop_name = format!(
            "_embed__font_{family}_{}_{}",
            if face.bold { "bold" } else { "medium" },
            if face.italic { "italic" } else { "normal" }
        );
        if embeds
            .iter()
            .any(|embed: &EmbedIr| embed.prop_name == prop_name)
        {
            continue;
        }
        let mut attrs = vec![("fontFamily".to_string(), family.to_string())];
        for source in &face.sources {
            match source {
                FontSource::Local(name) => attrs.push(("systemFont".to_string(), name.clone())),
                FontSource::Url(url) => attrs.push(("source".to_string(), url.clone())),
            }
        }
        for extra in &face.extra {
            attrs.push((
                dehyphenize(&extra.name),
                unquote(&extra.value.to_flex_string()).to_string(),
            ));
        }
        embeds.push(EmbedIr {
            prop_name,
            attrs,
            is_string: false,
            line: face.line,
        });
    }
    embeds
}
