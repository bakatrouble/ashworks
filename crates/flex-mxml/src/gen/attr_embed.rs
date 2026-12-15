//! MXML `@Embed(...)` attribute carriers (Java `AbstractBuilder.embed`
//! + `AtEmbed.create`/`createMangledName` + `ImplementationGenerator.
//! generateEmbeds`).
//!
//! An attribute value `@Embed(source='x.jpg')` becomes one generated
//! `[Embed(source="x.jpg")] private var _embed_mxml_…:Class;` carrier on
//! the document class; the assignment reads that carrier identifier.
//! The mangled name mirrors `AtEmbed.createMangledName`:
//!
//! - `attrs.hashCode()` = wrapping sum of `key.hashCode() ^ value.hashCode()`
//!   over the parsed `@Embed` argument map (`AtEmbed.getMetaDataMap`,
//!   `AtEmbed.java:327-345`);
//! - `source.resolve(path)` contributes `fileName.hashCode()` XORed into
//!   the hash when the file resolves (`AtEmbed.java:362-370`; `LocalFile`
//!   hashes its canonical path name, `LocalFile.java:184-187`);
//! - the base is `_embed_mxml_` + raw source + optional `_<symbol>` +
//!   optional `_s` for String-typed lvalues, scrubbed to identifier
//!   characters and suffixed with `_<abs(hash)>`
//!   (`AtEmbed.java:353-398`).
//!
//! Without an absolute document path (`GenOptions::embed_base`, hermetic
//! codegen), the resolved-file term is omitted: the name stays
//! deterministic and depends only on the `@Embed` arguments, mirroring
//! the `@font-face` reduced/full split in [`super::font_embed`].

use flex_css::java_hash::{attrs_hash, create_mangled_name, java_string_hash};

use super::values::escape_as3_string;

/// One generated MXML `@Embed` carrier declaration.
#[derive(Debug, Clone)]
pub(crate) struct AttrEmbed {
    /// Mangled carrier variable (`AtEmbed.getPropName`).
    pub(crate) prop: String,
    /// Ordered metadata attributes (`AtEmbed.getAttributes`).
    pub(crate) attrs: Vec<(String, String)>,
    /// `AtEmbed.getType()`: `String` for String-assignable lvalues.
    pub(crate) str_type: bool,
}

/// Split `@Embed(...)` arguments on top-level commas and parse each
/// `key=value` / positional value (`MetaDataParser.parse` shape).
fn parse_args(inner: &str) -> Vec<(Option<String>, String)> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in inner.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                current.push(ch);
            }
            ',' => {
                args.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        args.push(current);
    }
    args.into_iter()
        .filter_map(|raw| {
            let raw = raw.trim();
            if raw.is_empty() {
                return None;
            }
            let (key, value) = split_assignment(raw);
            Some((key, unquote(value.trim())))
        })
        .collect()
}

/// Find a top-level `=` outside quotes (first one).
fn split_assignment(raw: &str) -> (Option<String>, &str) {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (idx, ch) in raw.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '=' => {
                let key = raw[..idx].trim();
                return if key.is_empty() {
                    (None, raw[idx + 1..].trim())
                } else {
                    (Some(key.to_string()), raw[idx + 1..].trim())
                };
            }
            _ => {}
        }
    }
    (None, raw)
}

/// Strip one matching pair of surrounding quotes, honouring backslash
/// escapes (`MetaDataParser` string values).
fn unquote(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if first != '\'' && first != '"' || !text.ends_with(first) || text.len() < 2 {
        return text.to_string();
    }
    let inner = &text[1..text.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else {
            out.push(ch);
        }
    }
    if escaped {
        out.push('\\');
    }
    out
}

/// Java `LocalFile.resolve(path)` on the MXML source file: resolve
/// against the document directory, then canonical path name hash.
fn resolved_file_hash(embed_base: &str, path: &str) -> Option<i32> {
    let base = std::path::Path::new(embed_base);
    let parent = base.parent()?;
    let candidate = if std::path::Path::new(path).is_absolute() {
        std::path::PathBuf::from(path)
    } else {
        parent.join(path)
    };
    if !candidate.exists() {
        return None;
    }
    let canonical = std::fs::canonicalize(&candidate).ok()?;
    Some(java_string_hash(
        &canonical.to_string_lossy().replace('\\', "/"),
    ))
}

/// Parse one MXML attribute value starting with `@Embed(...)` into its
/// generated carrier declaration, or `None` when the shape is not an
/// embed directive.
pub(crate) fn parse_at_embed(
    value: &str,
    embed_base: Option<&str>,
    str_type: bool,
) -> Option<AttrEmbed> {
    let trimmed = value.trim();
    let inner = trimmed.strip_prefix("@Embed(")?;
    // Find the matching closing parenthesis (the call ends the value).
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut close = None;
    for (idx, ch) in inner.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            ')' => {
                close = Some(idx);
                break;
            }
            _ => {}
        }
    }
    let close = close?;
    if !inner[close + 1..].trim().is_empty() {
        return None;
    }
    let args = parse_args(&inner[..close]);
    if args.is_empty() {
        return None;
    }
    let positional_count = args.iter().filter(|(k, _)| k.is_none()).count();
    let named_source = args
        .iter()
        .find(|(k, _)| k.as_deref() == Some("source"))
        .map(|(_, v)| v.clone());
    // `AtEmbed.create` (Java): named `source`, else a single positional.
    let source_for_name = named_source.or_else(|| {
        if positional_count == 1 && args.iter().filter(|(k, _)| k.is_none()).count() == 1 {
            args.iter()
                .find(|(k, _)| k.is_none())
                .map(|(_, v)| v.clone())
        } else {
            None
        }
    });
    // `getMetaDataMap`: positional arguments land on the `source` key.
    let mut entries: Vec<(String, String)> = Vec::new();
    let put = |entries: &mut Vec<(String, String)>, key: &str, val: &str| {
        if let Some(slot) = entries.iter_mut().find(|(k, _)| k == key) {
            slot.1 = val.to_string();
        } else {
            entries.push((key.to_string(), val.to_string()));
        }
    };
    for (key, val) in &args {
        put(&mut entries, key.as_deref().unwrap_or("source"), val);
    }
    let key_refs: Vec<(&str, &str)> = entries
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let mut hash = attrs_hash(&key_refs);
    let mut buf = String::from("_embed_mxml_");
    if let Some(path) = &source_for_name {
        buf.push_str(path);
        if let Some(base) = embed_base
            && let Some(file_hash) = resolved_file_hash(base, path)
        {
            hash ^= file_hash;
        }
    } else if let Some(mime) = entries
        .iter()
        .find(|(k, _)| k == "mimeType")
        .map(|(_, v)| v.as_str())
    {
        buf.push_str(mime);
    }
    if let Some(symbol) = entries
        .iter()
        .find(|(k, _)| k == "symbol")
        .map(|(_, v)| v.as_str())
    {
        buf.push('_');
        buf.push_str(symbol);
    }
    if str_type {
        buf.push_str("_s");
    }
    let prop = create_mangled_name(&buf, hash);
    Some(AttrEmbed {
        prop,
        attrs: entries,
        str_type,
    })
}

/// `@Embed(...)`-valued `splashScreenImage` carrier
/// (`DocumentBuilder.generateLoaderInfo`, `DocumentBuilder.java:
/// 1304-1324`): unlike document attribute carriers, the splash
/// embed var lives on the generated loader class
/// (`PreLink.codegenEmbeddedApplicaitonAttributes`,
/// `PreLink.java:2153-2160`), and `info()` carries the prop name
/// (`PreLink.java:2215-2222`). The `AtEmbed.create` overload the
/// loader path uses passes `strType=false` (`AtEmbed.java:218-220`),
/// so the carrier is `:Class`.
#[derive(Debug, Clone)]
pub struct SplashEmbedCarrier {
    /// Mangled carrier variable (`AtEmbed.getPropName`).
    pub prop: String,
    /// Ordered metadata attributes (`AtEmbed.getAttributes`).
    pub attrs: Vec<(String, String)>,
}

impl SplashEmbedCarrier {
    /// `AtEmbed.codegenEmbedVar` (`AtEmbed.java:127-133`), joined
    /// with `MapEntryItemWithEquals` (`StringJoiner.java:108-117`).
    #[must_use]
    pub fn codegen_embed_var(&self) -> String {
        let params = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{k}=\"{}\"", escape_as3_string(v)))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "    [Embed({params})]\n    private static var {}:Class;\n",
            self.prop
        )
    }
}

/// Parse a `splashScreenImage="@Embed(...)"` root attribute value
/// into its loader carrier, or `None` for non-embed values.
#[must_use]
pub fn parse_splash_embed(value: &str, embed_base: Option<&str>) -> Option<SplashEmbedCarrier> {
    let embed = parse_at_embed(value.trim(), embed_base, false)?;
    Some(SplashEmbedCarrier {
        prop: embed.prop,
        attrs: embed.attrs,
    })
}
