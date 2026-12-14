//! Attribute values, bindings, and `fx:Style` rule parsing.

use super::model::ComponentInfo;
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
    // `TextParser.parseObject` (TextParser.java:486-509) tries
    // `parseNumber` for Object-typed values; `parseInt`/`parseUInt`
    // (TextParser.java:626-642) feed `Integer.decode`/`Long.decode`, which
    // accept a `#` hex prefix. A bare `#RRGGBB` is therefore a numeric
    // literal, not a string, even on an Object-typed property such as
    // `mx.states.SetStyle.value`.
    if value.trim().starts_with('#')
        && let Some(n) = super::names::color_value(value)
    {
        return n;
    }
    if is_bare_value(value) {
        value.to_string()
    } else {
        format!("\"{}\"", escape_as3_string(value))
    }
}

/// Whether the property/style `name` is declared `Class`- or
/// `Function`-typed in the component view. Java's `formatExpr`
/// (`ValueInitializer.java:1582-1596` for `classType`,
/// `:1598-1608` for `functionType`) emits those values bare — a
/// member expression / parsed function reference — never as a
/// string literal, unlike `String`/`Object` targets (`:1548-1567`).
/// The lvalue type comes from the property
/// (`StaticPropertyInitializer.java:44-46`) or the style
/// (`StyleInitializer.java:56-58`).
fn is_bare_ref_attr(name: &str, info: Option<&ComponentInfo>) -> bool {
    let Some(info) = info else {
        return false;
    };
    let from_prop = info
        .properties
        .get(name)
        .and_then(|p| p.type_name.as_deref())
        .is_some_and(|t| matches!(t, "Class" | "Function"));
    let from_style = info
        .styles
        .get(name)
        .and_then(Option::as_deref)
        .is_some_and(|t| matches!(t, "Class" | "Function"));
    from_prop || from_style
}

/// Java `TextParser.acceptsClassRef` (`TextParser.java:478-480`): a value of
/// type `Class`, `mx.core.IFactory` or `mx.core.IDeferredInstance` (Java
/// `StandardDefs.isInstanceGenerator`, `StandardDefs.java:863-866`) parses as
/// a class name, which `AbstractBuilder.className` (`AbstractBuilder.java:
/// 265-278`) emits as a bare identifier after importing it.
pub(crate) fn accepts_class_ref(ty: Option<&str>) -> bool {
    matches!(
        ty,
        Some(
            "Class"
                | "mx.core.IFactory"
                | "mx.core.IDeferredInstance"
                | "mx.core.ITransientDeferredInstance"
        )
    )
}

/// `TextParser.parseClassName` accepts a plain dotted identifier. Values
/// that are quoted strings, numbers or expressions stay on the string path.
fn is_class_name_text(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        })
}

/// Style rvalue for one `setStyle` argument: bare for
/// `Class`/`Function`-typed styles (see [`is_bare_ref_attr`]), otherwise
/// the plain literal rendering. Class-ref-typed (`skinClass`) values go
/// through the `TextParser.parseClassName` guard: only a plain dotted
/// identifier is emitted bare (trimmed), quoted/expression values stay
/// on the literal path.
pub(crate) fn style_value_expr(name: &str, value: &str, info: Option<&ComponentInfo>) -> String {
    if is_bare_ref_attr(name, info) && !value.trim().is_empty() {
        let ty = info
            .and_then(|info| info.styles.get(name))
            .and_then(Option::as_deref);
        if accepts_class_ref(ty) && !is_class_name_text(value) {
            return value_expr(value);
        }
        return value.trim().to_string();
    }
    value_expr(value)
}

/// One property assignment target + rvalue, with the type-directed
/// overrides the reference applies without a type table:
/// `width="100%"` → `percentWidth = 100.0`, `color="red"` → `16711680`.
/// Returns `(property, expression)`.
pub(crate) fn prop_assignment(
    prop: &str,
    value: &str,
    info: Option<&ComponentInfo>,
) -> (String, String) {
    if let Some((target, expr)) = percent_prop(prop, value, info) {
        return (target, expr);
    }
    if is_color_prop(prop, info)
        && let Some(n) = color_value(value)
    {
        return (prop.to_string(), n);
    }
    // `Class`/`Function`-typed targets take the value as a bare
    // member/function reference (`ValueInitializer.java:1582-1608`),
    // not a string literal.
    if is_bare_ref_attr(prop, info) && !value.trim().is_empty() {
        return (prop.to_string(), value.to_string());
    }
    (prop.to_string(), value_expr(value))
}

/// `@Resource(bundle='B', key='K')` → `(B, K)`. The reference lowers the
/// annotation to a `ResourceManager.getInstance().getString` call and
/// adds a `[ResourceBundle("B")]` metadata entry to the document class.
pub(crate) fn resource_bundle_key(value: &str) -> Option<(String, String)> {
    let inner = value.strip_prefix("@Resource(")?.strip_suffix(')')?;
    let argument = |name: &str| {
        let needle = format!("{name}=");
        let at = inner.find(&needle)? + needle.len();
        let rest = inner[at..].trim_start();
        let quote = rest.chars().next()?;
        if quote != '\'' && quote != '"' {
            return None;
        }
        let end = rest[1..].find(quote)? + 1;
        Some(rest[1..end].to_string())
    };
    Some((argument("bundle")?, argument("key")?))
}

/// Lower one `@Resource` property into its assignment line, import and
/// document-level metadata entry (in that order).
pub(crate) fn resource_assignment(prop: &str, value: &str) -> Option<(String, String, String)> {
    let (bundle, key) = resource_bundle_key(value)?;
    Some((
        format!("temp.{prop} = ResourceManager.getInstance().getString(\"{bundle}\", \"{key}\");"),
        "mx.resources.ResourceManager".to_string(),
        format!("[ResourceBundle(\"{bundle}\")]"),
    ))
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

pub(crate) use super::font_embed::FontEmbed;
mod styles;

pub(crate) use styles::{StyleRule, parse_style_rules, style_namespaces};
