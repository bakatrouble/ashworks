//! `@font-face` embed construction (`StyleModule.addFontFaceRule`
//! parity): prop naming (hash suffix via `font_hash`) and the
//! reference's full embed-params set.

use crate::model::{FontFaceRule, FontSource, Rule, StyleSheet};

use super::embeds::unquote;
use super::ir::{EmbedIr, dehyphenize};

/// Absolute resolved source path for a stylesheet-relative `url(…)`
/// (the reference's `_resolvedSource`).
fn resolved_font_source(sheet_path: &str, url: &str) -> String {
    if url.starts_with('/') {
        url.to_string()
    } else if let Some(dir) = sheet_path.rsplit_once('/') {
        format!("{}/{url}", dir.0)
    } else {
        url.to_string()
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
    // Java `StyleModule.addFontFaceRule` (`StyleModule.java:841-843`)
    // keeps the first rule per (family, bold, italic) via
    // `FontFaceRule.getRule` (`FontFaceRule.java:556-575`), whatever
    // sources later duplicates carry.
    let mut seen: Vec<(String, bool, bool)> = Vec::new();
    for rule in &sheet.rules {
        let Rule::FontFace(face) = rule else {
            continue;
        };
        let family = face.family.as_deref().unwrap_or("default");
        let key = (family.to_string(), face.bold, face.italic);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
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
        let extras: Vec<(String, String)> = face
            .extra
            .iter()
            .map(|extra| {
                (
                    dehyphenize(&extra.name),
                    unquote(&extra.value.to_flex_string()).to_string(),
                )
            })
            .collect();
        let attrs = font_face_attrs(face, family, file_path, extras);
        embeds.push(EmbedIr {
            prop_name,
            attrs,
            is_string: false,
            line: face.line,
        });
    }
    embeds
}

/// Ordered `[Embed(…)]` attrs for one `@font-face` rule. With the
/// stylesheet path known and a single source, the reference's full
/// param set (`_file`, `fontName`, source params, `mimeType`, style
/// params, `_line` — order mirrors `FontFaceRule.initialize`);
/// otherwise the legacy reduced form.
fn font_face_attrs(
    face: &FontFaceRule,
    family: &str,
    file_path: Option<&str>,
    extras: Vec<(String, String)>,
) -> Vec<(String, String)> {
    // Declared style params (`FontFaceRule`: emitted only when the
    // descriptor declares them; `FontTranscoder` reads them back to
    // set the DefineFont bold/italic flags).
    let style_attrs = |attrs: &mut Vec<(String, String)>| {
        if face.italic {
            attrs.push(("fontStyle".to_string(), "italic".to_string()));
        }
        if face.bold {
            attrs.push(("fontWeight".to_string(), "bold".to_string()));
        }
    };
    let hash_line = if face.hash_line != 0 {
        face.hash_line
    } else {
        face.line
    };
    match (file_path, face.sources.as_slice()) {
        (Some(path), [FontSource::Url(url)]) => {
            let resolved = resolved_font_source(path, url);
            let mime = if url.to_lowercase().ends_with(".swf") {
                "application/x-shockwave-flash"
            } else {
                "application/x-font"
            };
            let mut attrs = vec![
                ("_file".to_string(), path.to_string()),
                ("fontName".to_string(), family.to_string()),
                ("original".to_string(), url.clone()),
            ];
            attrs.extend(extras);
            attrs.push(("_resolvedSource".to_string(), resolved.clone()));
            attrs.push(("mimeType".to_string(), mime.to_string()));
            attrs.push(("source".to_string(), resolved));
            style_attrs(&mut attrs);
            attrs.push(("_line".to_string(), hash_line.to_string()));
            attrs
        }
        (Some(path), [FontSource::Local(name)]) => {
            let mut attrs = vec![
                ("_file".to_string(), path.to_string()),
                ("fontName".to_string(), family.to_string()),
                ("systemFont".to_string(), name.clone()),
            ];
            attrs.extend(extras);
            attrs.push(("mimeType".to_string(), "application/x-font".to_string()));
            style_attrs(&mut attrs);
            attrs.push(("_line".to_string(), hash_line.to_string()));
            attrs
        }
        _ => {
            let mut attrs = vec![("fontFamily".to_string(), family.to_string())];
            for source in &face.sources {
                match source {
                    FontSource::Local(name) => {
                        attrs.push(("systemFont".to_string(), name.clone()));
                    }
                    FontSource::Url(url) => attrs.push(("source".to_string(), url.clone())),
                }
            }
            style_attrs(&mut attrs);
            attrs.extend(extras);
            attrs
        }
    }
}
