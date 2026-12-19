//! Doc element builders for `asc -doc` (`DocCommentNode.emit`
//! attribute lists and `emitMetaDataComment` metadata blocks,
//! `DocCommentNode.java:146-521`, `ParameterListNode.java:75-144`).

use std::fmt::Write as _;

use asc_frontend::ast::{
    Attrs, ClassDef, Expr, ExprKind, FunctionDef, InterfaceDef, MetaData, TypeExpression,
};

use crate::asc::doc::{DocUnit, Scope, has_attr};

fn access_kind(attrs: &Attrs) -> &'static str {
    if has_attr(attrs, "protected") {
        "protected"
    } else if has_attr(attrs, "private") {
        "private"
    } else if has_attr(attrs, "public") {
        "public"
    } else {
        "internal"
    }
}

/// `DocCommentNode.getRefName` over a written type: dotted base
/// plus `$`-joined type arguments (`Vector.<T>` → `Vector$T`).
pub(crate) fn ref_name(ty: &TypeExpression) -> String {
    let mut out = ty.base.clone();
    for arg in &ty.args {
        out.push('$');
        out.push_str(&ref_name(arg));
    }
    out
}

/// Literal rendering for `defaultValue` / param defaults
/// (`DocCommentNode.java:236-272`, `ParameterListNode.java:106-139`):
/// numbers raw, strings decoded, booleans/null spelled, anything
/// else `unknown`.
pub(crate) fn literal_value(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Number(text) | ExprKind::Str(text) => text.clone(),
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::Null => "null".to_string(),
        _ => "unknown".to_string(),
    }
}

fn bool_str(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

#[allow(
    clippy::too_many_arguments,
    reason = "field element mirrors the reference attribute list"
)]
pub(crate) fn field_element(
    name: &str,
    fullname: &str,
    ty: &str,
    is_static: bool,
    is_const: bool,
    default: Option<&str>,
    body: &str,
) -> String {
    let mut attrs: Vec<(&str, &str)> = vec![
        ("name", name),
        ("fullname", fullname),
        ("type", ty),
        ("isStatic", bool_str(is_static)),
        ("isConst", bool_str(is_const)),
    ];
    if let Some(default) = default {
        attrs.push(("defaultValue", default));
    }
    element("field", &attrs, body)
}

pub(crate) fn method_element(def: &FunctionDef, name: &str, fullname: &str, body: &str) -> String {
    method_element_sig(name, fullname, &def.attrs, &def.sig, body)
}

pub(crate) fn method_element_sig(
    name: &str,
    fullname: &str,
    attrs: &Attrs,
    sig: &asc_frontend::ast::FunctionSig,
    body: &str,
) -> String {
    let mut owned: Vec<(String, String)> = vec![
        ("name".to_string(), name.to_string()),
        ("fullname".to_string(), fullname.to_string()),
        (
            "isStatic".to_string(),
            bool_str(has_attr(attrs, "static")).to_string(),
        ),
        (
            "isFinal".to_string(),
            bool_str(has_attr(attrs, "final")).to_string(),
        ),
        (
            "isOverride".to_string(),
            bool_str(has_attr(attrs, "override")).to_string(),
        ),
    ];
    // Signature canonical string (`ParameterListNode.java:75-144`,
    // `FunctionSignatureNode.java:80-93`): param triples only when
    // a parameter list is present.
    if !sig.params.is_empty() {
        let names: Vec<String> = sig.params.iter().map(|p| p.name.to_string()).collect();
        let types: Vec<String> = sig
            .params
            .iter()
            .map(|p| {
                if p.rest {
                    "restParam".to_string()
                } else {
                    p.ty.as_ref().map_or_else(String::new, ref_name)
                }
            })
            .collect();
        let defaults: Vec<String> = sig
            .params
            .iter()
            .map(|p| match &p.default {
                Some(expr) => literal_value(expr),
                None => "undefined".to_string(),
            })
            .collect();
        owned.push(("param_names".to_string(), names.join(";")));
        owned.push(("param_types".to_string(), types.join(";")));
        owned.push(("param_defaults".to_string(), defaults.join(";")));
    }
    let result = sig
        .return_type
        .as_ref()
        .map_or_else(|| "*".to_string(), ref_name);
    owned.push(("result_type".to_string(), result));
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    element("method", &refs, body)
}

pub(crate) fn class_rec(
    pkg: &str,
    unit: &DocUnit,
    def: &ClassDef,
    class_debug: &str,
    body: &str,
) -> String {
    let base = def
        .base
        .as_ref()
        .map_or_else(|| "Object".to_string(), ref_name);
    let mut owned: Vec<(String, String)> = vec![
        ("name".to_string(), def.name.to_string()),
        ("fullname".to_string(), class_debug.to_string()),
    ];
    if !unit.origin.is_empty() {
        owned.push(("sourcefile".to_string(), unit.origin.clone()));
    }
    owned.push(("namespace".to_string(), pkg.to_string()));
    owned.push(("access".to_string(), access_kind(&def.attrs).to_string()));
    owned.push(("baseclass".to_string(), base));
    if !def.interfaces.is_empty() {
        let ifaces: Vec<String> = def.interfaces.iter().map(ref_name).collect();
        owned.push(("interfaces".to_string(), ifaces.join(";")));
    }
    owned.push((
        "isFinal".to_string(),
        bool_str(has_attr(&def.attrs, "final")).to_string(),
    ));
    owned.push((
        "isDynamic".to_string(),
        bool_str(has_attr(&def.attrs, "dynamic")).to_string(),
    ));
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    element("classRec", &refs, body)
}

pub(crate) fn interface_rec(
    pkg: &str,
    unit: &crate::asc::doc::DocUnit,
    def: &InterfaceDef,
    class_debug: &str,
    body: &str,
) -> String {
    let bases = if def.bases.is_empty() {
        "Object".to_string()
    } else {
        def.bases.iter().map(ref_name).collect::<Vec<_>>().join(";")
    };
    let mut owned: Vec<(String, String)> = vec![
        ("name".to_string(), def.name.to_string()),
        ("fullname".to_string(), class_debug.to_string()),
    ];
    if !unit.origin.is_empty() {
        owned.push(("sourcefile".to_string(), unit.origin.clone()));
    }
    owned.push(("namespace".to_string(), pkg.to_string()));
    owned.push(("access".to_string(), access_kind(&def.attrs).to_string()));
    owned.push(("baseClasses".to_string(), bases));
    owned.push((
        "isFinal".to_string(),
        bool_str(has_attr(&def.attrs, "final")).to_string(),
    ));
    owned.push((
        "isDynamic".to_string(),
        bool_str(has_attr(&def.attrs, "dynamic")).to_string(),
    ));
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    element("interfaceRec", &refs, body)
}

/// `<metadata>` blocks for the ids the reference doc emitter
/// surfaces (`DocCommentNode.java:452-497`): `emitMetaDataComment`
/// with `isAttributeOfDefinition=true` (no inner text). Metadata
/// carrying its own doc comment (the `Style`/`Event`/`Effect`
/// inner-text form) is not distinguished here.
pub(crate) fn metadata_blocks(metadata: &[MetaData], owner: &str) -> String {
    let mut out = String::new();
    for md in metadata {
        if !matches!(
            md.id.as_str(),
            "Style"
                | "Event"
                | "Effect"
                | "Bindable"
                | "Deprecated"
                | "Exclude"
                | "DefaultProperty"
                | "SkinStates"
        ) {
            continue;
        }
        out.push_str("\n<metadata>\n");
        let _ = write!(out, "\n\t<{} ", md.id);
        let _ = write!(out, "owner='{owner}' ");
        if md.id == "SkinStates" {
            let states: Vec<&str> = md
                .items
                .iter()
                .filter(|item| item.key.is_none())
                .map(|item| item.value.as_str())
                .collect();
            if !states.is_empty() {
                let _ = write!(out, "states='{}' ", states.join(", "));
            }
        } else if md.items.is_empty() {
            let _ = write!(out, "name='{}' ", md.id);
        } else {
            let mut has_name = false;
            for item in &md.items {
                match &item.key {
                    None if !has_name => {
                        let _ = write!(out, "name='{}' ", item.value);
                        has_name = true;
                    }
                    None => {}
                    Some(key) => {
                        let _ = write!(out, "{key}='{}' ", item.value);
                    }
                }
            }
        }
        out.push_str(">\n");
        let _ = write!(out, "\n\t</{}>\n", md.id);
        out.push_str("</metadata>\n");
    }
    out
}

/// One doc element via genco-xml (single-quoted attrs; the raw
/// body carries doctext/metadata verbatim like the reference
/// `StringBuilder` appends). Empty bodies render as `\n` between
/// the tags, matching the reference `>\n</tag>` shape.
pub(crate) fn element(tag: &str, attrs: &[(&str, &str)], body: &str) -> String {
    let fallback = manual_element(tag, attrs, body);
    let gattrs: Vec<genco_xml::Attribute<'_>> = attrs
        .iter()
        .map(|(name, value)| genco_xml::Attribute { name, value })
        .collect();
    let mut tokens = genco_xml::Tokens::new();
    tokens.append(if body.is_empty() {
        "\n".to_string()
    } else {
        body.to_string()
    });
    let element = genco_xml::Element::tokens(tag, &gattrs, &tokens);
    let options = genco_xml::FormatOptions {
        attribute_quote: genco_xml::AttributeQuote::Single,
        ..genco_xml::FormatOptions::default()
    };
    options
        .format(&element)
        .map_or(fallback, |r| format!("{r}\n"))
}

fn manual_element(tag: &str, attrs: &[(&str, &str)], body: &str) -> String {
    let mut out = format!("<{tag}");
    for (name, value) in attrs {
        let _ = write!(out, " {name}='{}'", escape_attr(value));
    }
    out.push('>');
    if body.is_empty() {
        out.push('\n');
    } else {
        out.push_str(body);
    }
    let _ = writeln!(out, "</{tag}>");
    out
}

fn escape_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

pub(crate) fn scope_name(scope: Scope<'_>, unit: &DocUnit, file_name: &str, name: &str) -> String {
    match scope {
        Scope::Script => format!("{file_name}${}:{name}", unit.ticket),
        Scope::Package(pkg) if !pkg.is_empty() => format!("{pkg}.{name}"),
        Scope::Package(_) => name.to_string(),
    }
}

pub(crate) fn scope_pkg(scope: Scope<'_>) -> &str {
    match scope {
        Scope::Package(pkg) => pkg,
        Scope::Script => "",
    }
}

pub(crate) fn class_debug_name(scope: Scope<'_>, name: &str) -> String {
    match scope {
        Scope::Package(pkg) if !pkg.is_empty() => format!("{pkg}:{name}"),
        _ => name.to_string(),
    }
}

pub(crate) fn accessor_suffix(def: &FunctionDef) -> &'static str {
    if def.is_getter {
        "/get"
    } else if def.is_setter {
        "/set"
    } else {
        ""
    }
}
