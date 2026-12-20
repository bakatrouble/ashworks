//! Attribute values, bindings, and `fx:Style` rule parsing.

use super::model::ComponentInfo;
use super::names::{color_value, is_color_prop, percent_prop};

mod text_parser;

pub(crate) use text_parser::{
    ParsedValue, TextFlags, TextParseDiag, TextParseErrorKind, analyze_scoped_name,
    find_closing_token, find_nth_unescaped, java_double_to_string, parse_boolean, parse_class_name,
    parse_number, parse_percentage, parse_typed_value, parse_uint, parse_value,
};
pub use text_parser::{is_binding_expression, is_two_way_binding_expression, parse_string_list};

/// `{binding}` / `@{two-way}` values need the DataBinding phase:
/// `TextParser.isBindingExpression` (`TextParser.java:931-946`) —
/// an unescaped `{` with its matching unescaped `}` (nested pairs
/// counted by `StringUtils.findClosingToken`,
/// `StringUtils.java:250-271`).
pub(crate) fn is_binding_value(value: &str) -> bool {
    is_binding_expression(value)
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

/// Render one MXML attribute value as an AS3 rvalue (untyped:
/// `TextParser.parseObject` (`TextParser.java:486-509`) — Boolean,
/// then Array, then Number (`parseInt`/`parseNumber`, leading-zero
/// rejection at `TextParser.java:611-719`), else the raw text as a
/// string; `#RRGGBB` reads as a hex integer through
/// `Integer.decode`).
pub(crate) fn value_expr(value: &str) -> genco_lang_as3::Tokens {
    match parse_typed_value(value, "*", TextFlags::default()) {
        Ok(parsed) => parsed.format_for("*"),
        // `parseObject` always yields a value (its fallthrough is
        // the raw text), so this only guards future dispatch edits.
        Err(_) => super::genco_render::quoted(value),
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

/// Lvalue type for `name`: the property type wins over the style
/// type (`DeclarationHandler.java:81-129` resolves property before
/// style). `None` when the model does not harvest a type.
pub(crate) fn resolved_value_type(name: &str, info: Option<&ComponentInfo>) -> Option<String> {
    let info = info?;
    if let Some(prop) = info.properties.get(name) {
        return prop.type_name.clone();
    }
    info.styles.get(name).cloned().flatten()
}

/// Run `TextParser.parseValue` (`TextParser.java:386-473`) for one
/// typed lvalue and render the rvalue (`ValueInitializer.formatExpr`,
/// `ValueInitializer.java:1513-1643`). `None` on a parse error: the
/// compile fails on the diagnostic (`gen::validate`) and emission
/// falls back to the untyped rendering.
fn dispatch_render(
    name: &str,
    value: &str,
    ty: &str,
    info: Option<&ComponentInfo>,
    fxg: bool,
) -> Option<(Option<String>, genco_lang_as3::Tokens)> {
    let (percent_name, allow_pct) = match info.and_then(|i| i.properties.get(name)) {
        Some(prop) if prop.percent_proxy => (
            prop.percent_proxy_name.clone(),
            prop.percent_proxy_name.is_some(),
        ),
        _ => (None, false),
    };
    let flags = TextFlags {
        convert_color_names: is_color_prop(name, info),
        allow_percentages: allow_pct,
        fxg_document: fxg,
        ..Default::default()
    };
    match parse_typed_value(value, ty, flags) {
        // `AbstractBuilder.processPropertyText` swaps to the
        // `[PercentProxy]` property (`AbstractBuilder.java:380-383`).
        Ok(ParsedValue::Percentage(f)) => Some((
            percent_name,
            super::genco_render::raw(&java_double_to_string(f)),
        )),
        Ok(parsed) => Some((None, parsed.format_for(ty))),
        Err(_) => None,
    }
}

/// Style rvalue for one `setStyle` argument: the typed dispatch
/// (`AbstractBuilder.processStyleText`, `AbstractBuilder.java:632-651`)
/// — bare for `Class`/`Function`-typed styles (see
/// [`is_bare_ref_attr`]), quoted literals otherwise. Types the
/// harvest does not carry keep the legacy bare-ref heuristic.
pub(crate) fn style_value_expr(
    name: &str,
    value: &str,
    info: Option<&ComponentInfo>,
    fxg: bool,
) -> genco_lang_as3::Tokens {
    if let Some(ty) = info
        .and_then(|info| info.styles.get(name))
        .cloned()
        .flatten()
        && let Some((_, expr)) = dispatch_render(name, value, &ty, info, fxg)
    {
        return expr;
    }
    if is_bare_ref_attr(name, info) && !value.trim().is_empty() {
        return super::genco_render::raw(value.trim());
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
    fxg: bool,
) -> (String, genco_lang_as3::Tokens) {
    if let Some((target, expr)) = percent_prop(prop, value, info) {
        return (target, super::genco_render::raw(&expr));
    }
    if is_color_prop(prop, info)
        && let Some(n) = color_value(value)
    {
        return (prop.to_string(), super::genco_render::raw(&n));
    }
    if let Some(ty) = resolved_value_type(prop, info)
        && let Some((target, expr)) = dispatch_render(prop, value, &ty, info, fxg)
    {
        return (target.unwrap_or_else(|| prop.to_string()), expr);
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
pub(crate) fn resource_assignment(
    prop: &str,
    value: &str,
) -> Option<(genco_lang_as3::Tokens, String, genco_lang_as3::Tokens)> {
    let (bundle, key) = resource_bundle_key(value)?;
    Some((
        genco::quote!(temp.$prop = ResourceManager.getInstance().getString($(super::genco_render::quoted(&bundle)), $(super::genco_render::quoted(&key)));),
        "mx.resources.ResourceManager".to_string(),
        super::genco_render::raw(&format!("[ResourceBundle(\"{bundle}\")]")),
    ))
}

/// Split an attribute value into its `{binding}` sources (usually one).
/// Spans are the unescaped `{` … matching `}` pairs of
/// `TextParser.parseBindingExpression` (`TextParser.java:254-379`,
/// `StringUtils.findClosingToken` nesting counts), returned without
/// braces, trimmed, non-empty, each flagged when the span is
/// two-way (`@{…}`).
pub(crate) fn extract_binding_sources(value: &str) -> Vec<(genco_lang_as3::Tokens, bool)> {
    let mut out = Vec::new();
    let mut rest = value;
    while let Some(l) = find_nth_unescaped(b'{', 1, rest) {
        let two_way = rest[..l].ends_with('@');
        let Some(r) = find_closing_token(b'{', b'}', rest, l) else {
            break;
        };
        let src = rest[l + 1..r].trim();
        if !src.is_empty() {
            out.push((super::genco_render::raw(src), two_way));
        }
        rest = &rest[r + 1..];
    }
    out
}

/// Composed source for an attribute value carrying `{…}` spans
/// (none two-way) joined with literal runs: the reference builds
/// one binding whose source joins spans and literal runs with `+`
/// (`TextParser.parseBindingExpression`, TextParser.java:317-378):
/// `(a) + " " + (b)`, and for a single span with literal text
/// `"Go " + (who)`. A whitespace-only lead or tail is dropped
/// (TextParser.java:324-330, 368-374); an empty span becomes `''`
/// (:338-342). `None` keeps the per-span collection for a bare
/// single span (no literal text), two-way spans, and literals
/// containing backslash escapes.
pub(crate) fn compose_binding_source(value: &str) -> Option<genco_lang_as3::Tokens> {
    let mut parts: Vec<genco_lang_as3::Tokens> = Vec::new();
    let mut exprs = 0usize;
    let mut has_literal = false;
    let mut rest = value;
    while let Some(l) = find_nth_unescaped(b'{', 1, rest) {
        if rest[..l].ends_with('@') {
            return None;
        }
        let literal = &rest[..l];
        if literal.contains('\\') {
            return None;
        }
        let r = find_closing_token(b'{', b'}', rest, l)?;
        let src = rest[l + 1..r].trim();
        exprs += 1;
        if exprs == 1 {
            // Lead run: dropped when whitespace-only.
            if !literal.trim().is_empty() {
                parts.push(super::genco_render::quoted(literal));
                has_literal = true;
            }
        } else if !literal.is_empty() {
            // Middle run between spans: appended unconditionally.
            parts.push(super::genco_render::quoted(literal));
            has_literal = true;
        }
        parts.push(if src.is_empty() {
            super::genco_render::raw("('')")
        } else {
            genco::quote!(($src))
        });
        rest = &rest[r + 1..];
    }
    if exprs == 0 {
        return None;
    }
    if !rest.is_empty() {
        if rest.contains('\\') {
            return None;
        }
        // Tail run: dropped when whitespace-only.
        if !rest.trim().is_empty() {
            parts.push(super::genco_render::quoted(rest));
            has_literal = true;
        }
    }
    if exprs < 2 && !has_literal {
        return None;
    }
    let mut joined = genco_lang_as3::Tokens::new();
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            joined.append(" + ");
        }
        joined.append(part);
    }
    Some(joined)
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
