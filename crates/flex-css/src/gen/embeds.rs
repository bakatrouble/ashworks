//! `ClassReference` imports and `Embed` collection (`AtEmbed` parity).

use crate::model::{FontSource, Rule, StyleSheet};

use super::ir::{EmbedIr, ImportIr, StyleDefIr, dehyphenize};

/// Collect `ClassReference("…")` imports across defs, skipping
/// `ClassReference(null)`, in Java `HashSet` bucket order (mirrors
/// `StyleDef.extractImports`).
#[must_use]
pub fn collect_imports(defs: &[StyleDefIr]) -> Vec<ImportIr> {
    let mut imports = Vec::new();
    let mut push_value = |value: &str, line: u32| {
        if let Some(path) = class_reference_path(value)
            && !imports.iter().any(|import: &ImportIr| import.path == path)
        {
            imports.push(ImportIr { path, line });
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
    let keys: Vec<String> = imports.iter().map(|import| import.path.clone()).collect();
    crate::java_hash::hashmap_iteration_order(&keys)
        .into_iter()
        .map(|index| imports[index].clone())
        .collect()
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
/// `resolved_dir` is the stylesheet's absolute directory (Java
/// `PathResolver` root for `AtEmbed.createResolved` mangling); `None`
/// keeps positional names for unresolved embeds.
#[must_use]
pub fn collect_embeds(defs: &[StyleDefIr], resolved_dir: Option<&str>) -> Vec<EmbedIr> {
    let mut embeds = Vec::new();
    for def in defs {
        for decl in &def.declarations {
            for block in &decl.blocks {
                for prop in &block.props {
                    push_embed_value(&mut embeds, &prop.value, prop.line, resolved_dir);
                }
            }
        }
        for prop in &def.styles {
            push_embed_value(&mut embeds, &prop.value, prop.line, resolved_dir);
        }
    }
    embeds
}

/// Collect embeds from the sheet's declaration values directly (before
/// rendering rewrites resolved embeds to their var names).
#[must_use]
pub fn collect_embeds_from_sheet(sheet: &StyleSheet, resolved_dir: Option<&str>) -> Vec<EmbedIr> {
    fn walk(rules: &[Rule], embeds: &mut Vec<EmbedIr>, resolved_dir: Option<&str>) {
        for rule in rules {
            match rule {
                Rule::Style(style) => {
                    for decl in &style.declarations {
                        push_embed_value(
                            embeds,
                            &decl.value.to_flex_string(),
                            decl.line,
                            resolved_dir,
                        );
                    }
                }
                Rule::Media(media) => {
                    for style in &media.rules {
                        for decl in &style.declarations {
                            push_embed_value(
                                embeds,
                                &decl.value.to_flex_string(),
                                decl.line,
                                resolved_dir,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut embeds = Vec::new();
    walk(&sheet.rules, &mut embeds, resolved_dir);
    embeds
}

fn push_embed_value(embeds: &mut Vec<EmbedIr>, value: &str, line: u32, resolved_dir: Option<&str>) {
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
    let prop_name = embed_mangled_name(&args)
        .or_else(|| declaration_mangled_name(&args, resolved_dir))
        .unwrap_or_else(|| format!("_embed_css_{}", embeds.len()));
    embeds.push(EmbedIr {
        prop_name,
        attrs: args,
        is_string: false,
        line,
    });
}

/// Java-exact mangled name for an unresolved declaration `Embed(…)`
/// when the stylesheet's absolute directory is known: the resolved
/// source is `dir + source` (lexically normalized, `/` separators),
/// matching `PathResolver` + `LocalFile.getName()` on this platform.
fn declaration_mangled_name(
    attrs: &[(String, String)],
    resolved_dir: Option<&str>,
) -> Option<String> {
    let dir = resolved_dir?;
    let raw_source = attrs
        .iter()
        .find(|(k, _)| k == "source")
        .map(|(_, v)| v.clone())?;
    let truncated = raw_source.split('#').next()?;
    let resolved = if truncated.starts_with('/') {
        normalize_slash_path(truncated)
    } else {
        normalize_slash_path(&format!("{dir}/{truncated}"))
    };
    crate::java_hash::embed_css_declaration_var_name(attrs, &resolved)
}

/// Absolute parent directory of a stylesheet reporting name,
/// `/`-separated and lexically normalized (Java `LocalFile.getName()`
/// semantics for the `AtEmbed` resolved-source hash). This is the
/// `resolved_dir` gen callers supply for declaration-embed mangling.
#[must_use]
pub fn absolute_parent_dir(source_name: &str) -> Option<String> {
    let path = std::path::Path::new(source_name);
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    let parent = absolute.parent()?;
    let mut parts: Vec<String> = Vec::new();
    for component in parent.components() {
        use std::path::Component;
        match component {
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

/// Lexical `.`/`..` normalization of a `/`-separated absolute path
/// (no filesystem access, mirroring `LocalFile` name construction).
fn normalize_slash_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("/{}", parts.join("/"))
}

/// `AtEmbed` mangled variable name for compiler-resolved embeds (the
/// `_resolvedSource` arg is present only after resolution); positional
/// names for unresolved CSS embeds (documented deviation).
fn embed_mangled_name(attrs: &[(String, String)]) -> Option<String> {
    let resolved = attrs
        .iter()
        .find(|(key, _)| key == "_resolvedSource")
        .map(|(_, value)| value.clone())?;
    let pairs: Vec<(&str, &str)> = attrs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    crate::java_hash::embed_css_var_name(&pairs, &resolved)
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

pub(super) fn unquote(text: &str) -> &str {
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
    font_face_embeds_with_path(sheet, None)
}

/// [`font_face_embeds`] with the stylesheet path known: the prop name
/// carries the Java `AtEmbed.createMangledName` map hash
/// (`_embed__font_…_<abs(hash)>`), matching the reference unit names
/// (`Main__embed__font_…_<hash>`). The hash is over the Java
/// `FontFaceRule.initialize` embed-params map plus the `_file`/`_line`
/// entries `addFontFaceRule` adds before creating the `AtEmbed`.
#[must_use]
pub fn font_face_embeds_with_path(sheet: &StyleSheet, file_path: Option<&str>) -> Vec<EmbedIr> {
    let mut embeds = Vec::new();
    for rule in &sheet.rules {
        let Rule::FontFace(face) = rule else {
            continue;
        };
        let family = face.family.as_deref().unwrap_or("default");
        let base = format!(
            "_embed__font_{family}_{}_{}",
            if face.bold { "bold" } else { "medium" },
            if face.italic { "italic" } else { "normal" }
        );
        let prop_name = match file_path {
            Some(path) => crate::java_hash::create_mangled_name(
                &base,
                super::font_hash::font_embed_params_hash(face, path),
            ),
            None => base,
        };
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
        // Declared style params (`FontFaceRule`: emitted only when the
        // descriptor declares them; `FontTranscoder` reads them back to
        // set the DefineFont bold/italic flags).
        if face.italic {
            attrs.push(("fontStyle".to_string(), "italic".to_string()));
        }
        if face.bold {
            attrs.push(("fontWeight".to_string(), "bold".to_string()));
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
