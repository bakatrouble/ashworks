//! `@font-face` embed carriers (`StyleModule.addFontFaceRule`
//! parity): descriptor parsing, full embed-params construction, and
//! the `AtEmbed.createMangledName` hash suffix.

/// One `@font-face` embed carrier (`StyleModule.addFontFaceRule`
/// parity): the mangled var name plus ordered `[Embed]` attributes.
pub(crate) struct FontEmbed {
    pub(crate) prop: String,
    pub(crate) attrs: Vec<(String, String)>,
    /// `true` when the attrs are the reference's full embed-params
    /// set (single-quoted, suffixed prop, instance var); `false`
    /// keeps the legacy reduced params for path-less generation.
    pub(crate) full_params: bool,
    /// `@font-face` family + weight/style descriptors (the loader
    /// `info()` fonts entry groups by family).
    pub(crate) family: String,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
}

/// Java `String.hashCode()` over UTF-16 code units (mirrors
/// `flex-css`'s `java_string_hash`; `flex-mxml` sits below it).
fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
}

/// Java `HashMap.hashCode()` over the embed-params map (sum of
/// `key.hashCode() ^ value.hashCode()`), whose absolute value is
/// the `AtEmbed.createMangledName` suffix.
fn embed_params_hash(entries: &[(String, String)]) -> u32 {
    let mut hash: i32 = 0;
    for (key, value) in entries {
        hash = hash.wrapping_add(java_string_hash(key) ^ java_string_hash(value));
    }
    hash.unsigned_abs()
}

/// Absolute resolved source path for a `url(…)` source: the authored
/// value made absolute against the document's directory (the
/// reference's `_resolvedSource`).
fn resolved_source(file: &str, authored: &str) -> String {
    if authored.starts_with('/') {
        authored.to_string()
    } else if let Some(dir) = file.rsplit_once('/') {
        format!("{}/{authored}", dir.0)
    } else {
        authored.to_string()
    }
}

/// Parsed `@font-face` descriptors (before params construction).
struct ParsedFontFace {
    family: String,
    /// `("source", authored-url)` or `("systemFont", local-name)`.
    source: (String, String),
    bold: bool,
    italic: bool,
    extras: Vec<(String, String)>,
}

/// Parse one `@font-face { … }` block's descriptors. `src:` carries
/// one source: `url(…)` → `source=`, `local(…)` → `systemFont=`.
/// `None` without family or a recognized source.
fn parse_font_face(decls: &str) -> Option<ParsedFontFace> {
    let mut family: Option<String> = None;
    let mut source: Option<(String, String)> = None;
    let mut bold = false;
    let mut italic = false;
    let mut extras: Vec<(String, String)> = Vec::new();
    for decl in decls.split(';') {
        let decl = decl.trim();
        let Some((k, v)) = decl.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "fontFamily" | "font-family" => {
                family = Some(v.trim_matches('"').trim_matches('\'').to_string());
            }
            "src" => {
                if let Some(rest) = v.strip_prefix("url(") {
                    let url = rest.trim_end_matches(')').trim();
                    source = Some((
                        "source".to_string(),
                        url.trim_matches('"').trim_matches('\'').to_string(),
                    ));
                } else if let Some(rest) = v.strip_prefix("local(") {
                    let name = rest.trim_end_matches(')').trim();
                    source = Some((
                        "systemFont".to_string(),
                        name.trim_matches('"').trim_matches('\'').to_string(),
                    ));
                }
            }
            "fontWeight" | "font-weight" => bold = v.eq_ignore_ascii_case("bold"),
            "fontStyle" | "font-style" => italic = v.eq_ignore_ascii_case("italic"),
            _ => extras.push((
                super::style_values::dehyphenize(k),
                v.trim_matches('"').trim_matches('\'').to_string(),
            )),
        }
    }
    Some(ParsedFontFace {
        family: family?,
        source: source?,
        bold,
        italic,
        extras,
    })
}

/// Build a [`FontEmbed`] from parsed descriptors. With `embed_base`
/// (absolute document path) the embed carries the reference's full
/// params (`_file`/`_line` included) and the hash-suffixed mangled
/// name; without it, the legacy reduced form.
pub(crate) fn font_face_embed(
    decls: &str,
    line: u32,
    embed_base: Option<&str>,
) -> Option<FontEmbed> {
    let ParsedFontFace {
        family,
        source: (source_key, source_value),
        bold,
        italic,
        extras,
    } = parse_font_face(decls)?;
    let base = format!(
        "_embed__font_{family}_{}_{}",
        if bold { "bold" } else { "medium" },
        if italic { "italic" } else { "normal" }
    );
    let Some(file) = embed_base else {
        let mut attrs = vec![
            ("fontFamily".to_string(), family.clone()),
            (source_key, source_value),
        ];
        attrs.extend(extras);
        return Some(FontEmbed {
            prop: base,
            attrs,
            full_params: false,
            family,
            bold,
            italic,
        });
    };
    let mime = if source_key == "source" && source_value.to_lowercase().ends_with(".swf") {
        "application/x-shockwave-flash"
    } else {
        "application/x-font"
    };
    let mut attrs: Vec<(String, String)> = vec![
        ("_file".to_string(), file.to_string()),
        ("fontName".to_string(), family.clone()),
    ];
    if source_key == "source" {
        let resolved = resolved_source(file, &source_value);
        attrs.push(("original".to_string(), source_value.clone()));
        attrs.extend(extras.iter().cloned());
        attrs.push(("_resolvedSource".to_string(), resolved.clone()));
        attrs.push(("mimeType".to_string(), mime.to_string()));
        attrs.push(("source".to_string(), resolved));
    } else {
        attrs.push(("systemFont".to_string(), source_value.clone()));
        attrs.extend(extras.iter().cloned());
        attrs.push(("mimeType".to_string(), mime.to_string()));
    }
    if italic {
        attrs.push(("fontStyle".to_string(), "italic".to_string()));
    }
    if bold {
        attrs.push(("fontWeight".to_string(), "bold".to_string()));
    }
    attrs.push(("_line".to_string(), line.to_string()));
    // Hash over the params map as `FontFaceRule.initialize` builds it:
    // mimeType/fontName/source-or-systemFont + hashed extras (by
    // camelCase key) + weight/style + _file/_line (+_pathsep).
    let mut entries: Vec<(String, String)> = vec![
        ("mimeType".to_string(), mime.to_string()),
        ("fontName".to_string(), family.clone()),
        (source_key.clone(), source_value),
    ];
    for (k, v) in &extras {
        if matches!(
            k.as_str(),
            "unicodeRange" | "advancedAntiAliasing" | "flashType" | "embedAsCFF"
        ) {
            let key = if k == "flashType" {
                "advancedAntiAliasing"
            } else {
                k.as_str()
            };
            entries.push((key.to_string(), v.clone()));
        }
    }
    if bold {
        entries.push(("fontWeight".to_string(), "bold".to_string()));
    }
    if italic {
        entries.push(("fontStyle".to_string(), "italic".to_string()));
    }
    entries.push(("_file".to_string(), file.to_string()));
    if file.contains('\\') {
        entries.push(("_pathsep".to_string(), "true".to_string()));
    }
    entries.push(("_line".to_string(), line.to_string()));
    let suffix = embed_params_hash(&entries);
    Some(FontEmbed {
        prop: format!("{base}_{suffix}"),
        attrs,
        full_params: true,
        family,
        bold,
        italic,
    })
}
