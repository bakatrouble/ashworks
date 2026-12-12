//! Attribute values, bindings, and `fx:Style` rule parsing.

use crate::dom::Tag;

use super::GenError;
use super::manifest::component_class;
use super::names::{color_value, is_color_prop, percent_prop};

/// `{binding}` / `@{two-way}` values need the DataBinding phase.
pub(crate) fn is_binding_value(value: &str) -> bool {
    value.contains('{') && value.contains('}')
}

/// Bare (unquoted) value test: booleans/null, and plain decimal numbers
/// without a leading zero (`number="00"` on `fx:Object` stays a string —
/// it would corrupt to `0` otherwise) or a trailing dot
/// (`sequenceLabel="1."` is a `String`-typed property in the reference,
/// which quotes it; a trailing dot never means a bare number here).
fn is_bare_value(value: &str) -> bool {
    match value {
        "true" | "false" | "null" | "undefined" => return true,
        _ => {}
    }
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16).is_ok();
    }
    if value.starts_with('-') {
        return value.parse::<f64>().is_ok();
    }
    if value.len() > 1 && value.starts_with('0') && !value.starts_with("0.") {
        return false;
    }
    if value.ends_with('.') {
        return false;
    }
    // `f64::from_str` also accepts "inf"/"NaN"/"1e3" — all fine bare.
    value.parse::<f64>().is_ok()
}

pub(crate) fn escape_as3_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

/// Render one MXML attribute value as an AS3 rvalue.
pub(crate) fn value_expr(value: &str) -> String {
    if is_bare_value(value) {
        value.to_string()
    } else {
        format!("\"{}\"", escape_as3_string(value))
    }
}

/// One property assignment target + rvalue, with the type-directed
/// overrides the reference applies without a type table:
/// `width="100%"` → `percentWidth = 100.0`, `color="red"` → `16711680`.
/// Returns `(property, expression)`.
pub(crate) fn prop_assignment(prop: &str, value: &str) -> (String, String) {
    if let Some((target, expr)) = percent_prop(prop, value) {
        return (target, expr);
    }
    if is_color_prop(prop)
        && let Some(n) = color_value(value)
    {
        return (prop.to_string(), n);
    }
    (prop.to_string(), value_expr(value))
}

/// Split an attribute value into its `{binding}` sources (usually one).
/// Non-nested `{…}` spans only — the `flex-as3` step splitter handles
/// the inside; spans are returned without braces, trimmed, non-empty,
/// each flagged when the span is two-way (`@{…}`).
pub(crate) fn extract_binding_sources(value: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut rest = value;
    while let Some(l) = rest.find('{') {
        let two_way = rest[..l].ends_with('@');
        let after = &rest[l + 1..];
        match after.find('}') {
            Some(r) => {
                let src = after[..r].trim();
                if !src.is_empty() {
                    out.push((src.to_string(), two_way));
                }
                rest = &after[r + 1..];
            }
            None => break,
        }
    }
    out
}

/// Composed source for an attribute value carrying several `{…}`
/// spans (none two-way): the reference builds one binding whose
/// source joins spans and literal runs with `+` (`TextParser`):
/// `(a) + " " + (b)`. `None` keeps the per-span collection for
/// single-span values, two-way spans, and literals containing
/// backslash escapes.
pub(crate) fn compose_binding_source(value: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut exprs = 0usize;
    let mut rest = value;
    while let Some(l) = rest.find('{') {
        if rest[..l].ends_with('@') {
            return None;
        }
        let literal = &rest[..l];
        if literal.contains('\\') {
            return None;
        }
        let after = &rest[l + 1..];
        let r = after.find('}')?;
        let src = after[..r].trim();
        if src.is_empty() {
            return None;
        }
        exprs += 1;
        if !literal.is_empty() {
            parts.push(format!("\"{}\"", escape_as3_string(literal)));
        }
        parts.push(format!("({src})"));
        rest = &after[r + 1..];
    }
    if exprs < 2 {
        return None;
    }
    if !rest.is_empty() {
        if rest.contains('\\') {
            return None;
        }
        parts.push(format!("\"{}\"", escape_as3_string(rest)));
    }
    Some(parts.join(" + "))
}

/// `fx:Binding source="{x}"` and `source="x"` spell the same source.
pub(crate) fn strip_braces(s: &str) -> String {
    let t = s.trim();
    if t.starts_with('{') && t.ends_with('}') && t.len() >= 2 {
        t[1..t.len() - 1].trim().to_string()
    } else {
        t.to_string()
    }
}

/// One `selector { prop: value; … }` rule with the selector resolved to
/// the dotted form `CSSSelector` takes (`s|Button` →
//  `spark.components.Button`, via the document's prefix map).
pub(crate) struct StyleRule {
    pub(crate) selector: String,
    pub(crate) declarations: Vec<(String, String)>,
}

/// One `@font-face` embed carrier (`StyleModule.addFontFaceRule`
/// parity): the mangled var name plus ordered `[Embed]` attributes.
pub(crate) struct FontEmbed {
    pub(crate) prop: String,
    pub(crate) attrs: Vec<(String, String)>,
    /// `@font-face` family + weight/style descriptors (the loader
    /// `info()` fonts entry groups by family).
    pub(crate) family: String,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
}

/// Parse one `@font-face { … }` block's descriptors into a
/// [`FontEmbed`]. `src:` carries one source: `url(…)` → `source=`,
/// `local(…)` → `systemFont=` (the reference stages both as embed
/// classes and registers both in the loader `fonts:` entry).
/// `None` without family or a recognized source.
fn font_face_embed(decls: &str) -> Option<FontEmbed> {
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
    let family = family?;
    let source = source?;
    let prop = format!(
        "_embed__font_{family}_{}_{}",
        if bold { "bold" } else { "medium" },
        if italic { "italic" } else { "normal" }
    );
    let mut attrs = vec![("fontFamily".to_string(), family.clone()), source];
    attrs.extend(extras);
    Some(FontEmbed {
        prop,
        attrs,
        family,
        bold,
        italic,
    })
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
) -> Result<(Vec<StyleRule>, Vec<FontEmbed>), GenError> {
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
            if let Some(embed) = font_face_embed(decls)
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
                        super::style_values::dehyphenize(k.trim()),
                        super::style_values::style_value_expr(v.trim()),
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
