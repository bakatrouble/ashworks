#![allow(
    clippy::format_push_string,
    reason = "emitter assembly mirrors the reference Java StringBuilder appends"
)]
//! `toplevel.xml` emission, mirroring the reference intermediate
//! (`TopLevelGenerator.java:83-548`): `<asdoc>` root holding
//! `packageRec`/`classRec`/`interfaceRec`/`method`/`field` records,
//! CDATA description and tag bodies, `;`-joined parameter triples,
//! `undefined`/`*` placeholders. Reference quirks kept where cheap:
//! `restParam` type, `/get`·`/set` fullnames, access-prefixed
//! internal segments. Attribute values are escaped (the reference
//! appends them raw).

use crate::model::{Document, Member, MemberKind, PackageDef, TypeDef, TypeKind};

/// Render the whole document as `toplevel.xml` text.
#[must_use]
pub fn emit_toplevel_xml(doc: &Document) -> String {
    let mut out = String::from("<asdoc>\n");
    for pkg in &doc.packages {
        if !pkg.doc.description.is_empty() || !pkg.doc.tags.is_empty() {
            emit_package(&mut out, pkg);
        }
    }
    let mut types: Vec<&TypeDef> = doc.packages.iter().flat_map(|p| &p.types).collect();
    types.sort_by_key(|a| a.fullname());
    for ty in &types {
        emit_type(&mut out, ty);
    }
    let mut methods: Vec<(&PackageDef, Option<&TypeDef>, &Member)> = Vec::new();
    let mut fields: Vec<(&PackageDef, Option<&TypeDef>, &Member)> = Vec::new();
    for pkg in &doc.packages {
        for member in &pkg.members {
            if member.kind == MemberKind::Field {
                fields.push((pkg, None, member));
            } else {
                methods.push((pkg, None, member));
            }
        }
        for ty in &pkg.types {
            for member in &ty.members {
                if member.kind == MemberKind::Field {
                    fields.push((pkg, Some(ty), member));
                } else {
                    methods.push((pkg, Some(ty), member));
                }
            }
        }
    }
    // Reference order: plain methods by name, then accessors, then
    // fields by name (probe of SDK 4.16.1 `toplevel.xml`).
    methods.sort_by(|a, b| {
        a.2.is_accessor()
            .cmp(&b.2.is_accessor())
            .then_with(|| a.2.name.cmp(&b.2.name))
            .then_with(|| member_fullname(a.0, a.1, a.2).cmp(&member_fullname(b.0, b.1, b.2)))
    });
    fields.sort_by(|a, b| {
        a.2.name
            .cmp(&b.2.name)
            .then_with(|| member_fullname(a.0, a.1, a.2).cmp(&member_fullname(b.0, b.1, b.2)))
    });
    for &(pkg, owner, member) in &methods {
        emit_method(&mut out, &member_fullname(pkg, owner, member), member);
    }
    for &(pkg, owner, member) in &fields {
        emit_field(&mut out, &member_fullname(pkg, owner, member), member);
    }
    out.push_str("\n</asdoc>\n");
    out
}

fn member_fullname(pkg: &PackageDef, owner: Option<&TypeDef>, member: &Member) -> String {
    match owner {
        Some(ty) => member.fullname(ty),
        None => {
            if pkg.name.is_empty() {
                member.name.clone()
            } else {
                format!("{}:{}", pkg.name, member.name)
            }
        }
    }
}

fn emit_package(out: &mut String, pkg: &PackageDef) {
    out.push_str(&format!(
        "\n<packageRec name='{}' fullname='{}'>",
        esc_attr(&pkg.name),
        esc_attr(&pkg.name)
    ));
    emit_description(out, &pkg.doc);
    emit_tags(out, pkg);
    out.push_str("\n</packageRec>");
}

fn emit_type(out: &mut String, ty: &TypeDef) {
    let tag = if ty.kind == TypeKind::Interface {
        "interfaceRec"
    } else {
        "classRec"
    };
    out.push_str(&format!(
        "\n<{tag} name='{}' fullname='{}'",
        esc_attr(&ty.name),
        esc_attr(&ty.fullname())
    ));
    if !ty.source_file.is_empty() {
        out.push_str(&format!(" sourcefile='{}'", esc_attr(&ty.source_file)));
    }
    out.push_str(&format!(
        " namespace='{}' access='{}' ",
        esc_attr(&ty.package),
        esc_attr(ty.access.as_str())
    ));
    if ty.kind == TypeKind::Interface {
        let bases: Vec<String> = ty.bases.iter().map(|b| colon_form(b)).collect();
        out.push_str(&format!("baseClasses='{}' ", esc_attr(&bases.join(";"))));
    } else {
        let base = ty
            .base
            .as_deref()
            .map_or_else(|| "Object".to_string(), colon_form);
        out.push_str(&format!("baseclass='{}' ", esc_attr(&base)));
        if !ty.interfaces.is_empty() {
            let ifaces: Vec<String> = ty.interfaces.iter().map(|i| colon_form(i)).collect();
            out.push_str(&format!("interfaces='{}' ", esc_attr(&ifaces.join(";"))));
        }
    }
    out.push_str(&format!(
        "isFinal='{}' isDynamic='{}' >",
        ty.is_final, ty.is_dynamic
    ));
    emit_description(out, &ty.doc);
    emit_tags(out, ty);
    emit_metadata(out, &ty.metadata, &ty.fullname());
    out.push_str(&format!("\n</{tag}>"));
}

fn emit_method(out: &mut String, fullname: &str, member: &Member) {
    out.push_str(&format!(
        "\n<method name='{}' fullname='{}' isStatic='{}' isFinal='{}' isOverride='{}' ",
        esc_attr(&member.name),
        esc_attr(fullname),
        member.is_static,
        member.is_final,
        member.is_override
    ));
    if !member.params.is_empty() {
        let names: Vec<&str> = member.params.iter().map(|p| p.name.as_str()).collect();
        let types: Vec<String> = member
            .params
            .iter()
            .map(|p| {
                if p.rest {
                    "restParam".to_string()
                } else {
                    p.ty.as_deref().map_or_else(|| "*".to_string(), colon_form)
                }
            })
            .collect();
        let defaults: Vec<String> = member
            .params
            .iter()
            .map(|p| {
                p.default
                    .as_deref()
                    .map_or("undefined", xml_default)
                    .to_string()
            })
            .collect();
        out.push_str(&format!(
            " param_names='{}' param_types='{}' param_defaults='{}'",
            esc_attr(&names.join(";")),
            esc_attr(&types.join(";")),
            esc_attr(&defaults.join(";"))
        ));
    }
    let result = member
        .ty
        .as_deref()
        .map_or_else(|| "*".to_string(), colon_form);
    out.push_str(&format!(" result_type='{}'>", esc_attr(&result)));
    emit_description(out, &member.doc);
    emit_tags(out, member);
    emit_metadata(out, &member.metadata, fullname);
    out.push_str("\n</method>");
}

fn emit_field(out: &mut String, fullname: &str, member: &Member) {
    out.push_str(&format!(
        "\n<field name='{}' fullname='{}' type='{}' isStatic='{}' isConst='{}' ",
        esc_attr(&member.name),
        esc_attr(fullname),
        esc_attr(&member.ty.as_deref().map_or_else(String::new, colon_form)),
        member.is_static,
        member.is_const
    ));
    if let Some(default) = &member.default {
        out.push_str(&format!(
            "defaultValue='{}' ",
            esc_attr(xml_default(default))
        ));
    }
    out.push('>');
    emit_description(out, &member.doc);
    emit_tags(out, member);
    emit_metadata(out, &member.metadata, fullname);
    out.push_str("\n</field>");
}

fn emit_description(out: &mut String, doc: &crate::model::DocComment) {
    if !doc.description.is_empty() {
        append_tag(out, "description", &doc.description);
    }
}

fn emit_tags(out: &mut String, holder: &dyn TagHolder) {
    for tag in holder.tags() {
        append_tag(out, &tag.name, &tag.value);
    }
}

/// Tag list accessor shared by the emit targets.
trait TagHolder {
    fn tags(&self) -> &[crate::model::DocTag];
}

impl TagHolder for PackageDef {
    fn tags(&self) -> &[crate::model::DocTag] {
        &self.doc.tags
    }
}

impl TagHolder for TypeDef {
    fn tags(&self) -> &[crate::model::DocTag] {
        &self.doc.tags
    }
}

impl TagHolder for Member {
    fn tags(&self) -> &[crate::model::DocTag] {
        &self.doc.tags
    }
}

fn append_tag(out: &mut String, name: &str, value: &str) {
    out.push_str(&format!("\n<{name}><![CDATA[{}]]></{name}>", cdata(value)));
}

fn emit_metadata(out: &mut String, metadata: &[crate::model::Metadata], owner: &str) {
    for meta in metadata {
        out.push_str(&format!(
            "\n<metadata>\n\t<{} owner='{}' ",
            meta.name,
            esc_attr(owner)
        ));
        for arg in &meta.args {
            match &arg.key {
                Some(key) => {
                    out.push_str(&format!("{}='{}' ", esc_attr(key), esc_attr(&arg.value)));
                }
                None => out.push_str(&format!("value='{}' ", esc_attr(&arg.value))),
            }
        }
        out.push_str(&format!(">\n\t</{}>\n</metadata>", meta.name));
    }
}

/// Dotted qualified type → reference fullname form (`a.b.C` → `a.b:C`)
/// for plain names; generic/annotated types keep the source form
/// (the reference mangles `Vector.<int>` to `Vector$int` — deferred).
fn colon_form(ty: &str) -> String {
    if ty.contains('<') || ty.contains('*') || ty.contains('?') {
        return ty.to_string();
    }
    match ty.rfind('.') {
        Some(at) => format!("{}:{}", &ty[..at], &ty[at + 1..]),
        None => ty.to_string(),
    }
}

fn esc_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn cdata(value: &str) -> String {
    value.replace("]]>", "]]]]><![CDATA[>")
}

/// Reference `param_defaults`/`defaultValue` use the literal value:
/// strings lose their quotes (`"hi"` → `hi`).
fn xml_default(source_text: &str) -> &str {
    let text = source_text.trim();
    if text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('\'') && text.ends_with('\'')))
    {
        &text[1..text.len() - 1]
    } else {
        text
    }
}
