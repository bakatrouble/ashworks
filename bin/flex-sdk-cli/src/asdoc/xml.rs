#![expect(
    clippy::format_push_string,
    reason = "emitter assembly mirrors the reference Java StringBuilder appends"
)]
//! `toplevel.xml` emission, mirroring the reference intermediate
//! (`TopLevelGenerator.java:57-548`):
//!
//! - Flat record stream inside `<asdoc>`: `packageRec` (only when a
//!   package doc comment exists, named `pkg.null` / `.null` as
//!   probed), then per class/interface its own record followed by
//!   its members in `CommentsTable` `KeyPair` order: methods and
//!   constructors (type 3) by name, getters (4) by name, setters
//!   (5) by name, fields (6) by name — probed
//!   (`ClassTable.java:2044-2068`, `TopLevelGenerator.java:57-76`).
//!   Package-level functions/variables follow the package's types.
//! - Descriptions as CDATA, then tags in `getAllTags` LinkedHashMap
//!   order (`ClassTable.java:1714-1744`), booleans emitted empty.
//! - Parameter triples `;`-joined, `restParam`, `undefined`/`*`
//!   placeholders, access-prefixed fullnames, `/get` `/set`
//!   suffixes (existing reference-probed shapes).
//! - Type references resolved through the documented set + SWC
//!   catalog names (`resolve::RefContext`); unresolved names keep
//!   the source spelling (gap: no player-global/ABC resolution,
//!   `Vector.<T>` stays source form vs `Vector$T`).
//! - Attribute values are escaped (the reference appends raw).
//!   Tag scaffolding renders through genco-xml items
//!   (`xml_genco`, single-quoted attributes; enumerated
//!   spacing/escaping deltas in `docs/workflow/asdoc-gencode.md`),
//!   bodies stay raw.

use std::collections::HashSet;

use crate::asdoc::model::{Document, Member, MemberKind, PackageDef, TypeDef, TypeKind};
use crate::asdoc::resolve::RefContext;
use crate::asdoc::xml_genco::{append_tag, esc_attr, xml_default};
use crate::asdoc::xml_meta::{emit_metadata, emit_tags};

/// Render the whole document as `toplevel.xml` text (document-only
/// resolution; run-time passes the SWC-aware context).
#[must_use]
pub fn emit_toplevel_xml(doc: &Document) -> String {
    let empty = HashSet::new();
    let ctx = RefContext::new(doc, &empty);
    emit_toplevel_xml_with(doc, &ctx)
}

/// Render `toplevel.xml` with the given reference-resolution context.
#[must_use]
pub fn emit_toplevel_xml_with(doc: &Document, ctx: &RefContext<'_>) -> String {
    let mut out = String::from("<asdoc>\n");
    for pkg in &doc.packages {
        let mut package_rec_emitted = false;
        let has_pkg_doc = !pkg.doc.description.is_empty() || !pkg.doc.tags.is_empty();
        for ty in &pkg.types {
            if has_pkg_doc && !package_rec_emitted {
                emit_package(&mut out, pkg);
                package_rec_emitted = true;
            }
            emit_type(&mut out, ctx, ty);
            emit_type_members(&mut out, ctx, ty);
        }
        if !pkg.members.is_empty() {
            if has_pkg_doc && !package_rec_emitted {
                emit_package(&mut out, pkg);
            }
            emit_package_members(&mut out, ctx, pkg);
        }
    }
    out.push_str("\n</asdoc>\n");
    out
}

fn package_member_fullname(pkg: &PackageDef, member: &Member) -> String {
    if pkg.name.is_empty() {
        member.name.clone()
    } else {
        format!("{}:{}", pkg.name, member.name)
    }
}

fn emit_package(out: &mut String, pkg: &PackageDef) {
    let fullname = crate::asdoc::model::package_fullname(&pkg.name);
    let attrs = vec![("name", fullname.clone()), ("fullname", fullname.clone())];
    let fallback = format!(
        "<packageRec name='{}' fullname='{}'>",
        esc_attr(&fullname),
        esc_attr(&fullname)
    );
    out.push('\n');
    out.push_str(&crate::asdoc::xml_genco::open_or(
        "packageRec",
        &attrs,
        fallback,
    ));
    emit_description(out, &pkg.doc);
    emit_tags(out, &pkg.doc);
    out.push_str("\n</packageRec>");
}

fn emit_type(out: &mut String, ctx: &RefContext<'_>, ty: &TypeDef) {
    let tag = if ty.kind == TypeKind::Interface {
        "interfaceRec"
    } else {
        "classRec"
    };
    let mut attrs: Vec<(&str, String)> =
        vec![("name", ty.name.clone()), ("fullname", ty.fullname())];
    let mut fallback = format!(
        "<{tag} name='{}' fullname='{}'",
        esc_attr(&ty.name),
        esc_attr(&ty.fullname())
    );
    if !ty.source_file.is_empty() {
        attrs.push(("sourcefile", ty.source_file.clone()));
        fallback.push_str(&format!(" sourcefile='{}'", esc_attr(&ty.source_file)));
    }
    attrs.push(("namespace", ty.package.clone()));
    attrs.push(("access", ty.access.as_str().to_string()));
    fallback.push_str(&format!(
        " namespace='{}' access='{}' ",
        esc_attr(&ty.package),
        esc_attr(ty.access.as_str())
    ));
    if ty.kind == TypeKind::Interface {
        let bases: Vec<String> = ty.bases.iter().map(|b| ctx.display(ty, b)).collect();
        attrs.push(("baseClasses", bases.join(";")));
        fallback.push_str(&format!("baseClasses='{}' ", esc_attr(&bases.join(";"))));
    } else {
        let base = ty
            .base
            .as_deref()
            .map_or_else(|| "Object".to_string(), |b| ctx.display(ty, b));
        attrs.push(("baseclass", base.clone()));
        fallback.push_str(&format!("baseclass='{}' ", esc_attr(&base)));
        if !ty.interfaces.is_empty() {
            let ifaces: Vec<String> = ty.interfaces.iter().map(|i| ctx.display(ty, i)).collect();
            attrs.push(("interfaces", ifaces.join(";")));
            fallback.push_str(&format!("interfaces='{}' ", esc_attr(&ifaces.join(";"))));
        }
    }
    attrs.push(("isFinal", ty.is_final.to_string()));
    attrs.push(("isDynamic", ty.is_dynamic.to_string()));
    fallback.push_str(&format!(
        "isFinal='{}' isDynamic='{}' >",
        ty.is_final, ty.is_dynamic
    ));
    out.push('\n');
    out.push_str(&crate::asdoc::xml_genco::open_or(tag, &attrs, fallback));
    emit_description(out, &ty.doc);
    emit_tags(out, &ty.doc);
    emit_metadata(out, &ty.metadata, &ty.fullname());
    out.push_str(&format!("\n</{tag}>"));
}

fn emit_type_members(out: &mut String, ctx: &RefContext<'_>, ty: &TypeDef) {
    let mut methods: Vec<&Member> = ty
        .members
        .iter()
        .filter(|m| matches!(m.kind, MemberKind::Method | MemberKind::Constructor))
        .collect();
    let mut getters: Vec<&Member> = ty
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Getter)
        .collect();
    let mut setters: Vec<&Member> = ty
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Setter)
        .collect();
    let mut fields: Vec<&Member> = ty
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Field)
        .collect();
    for list in [&mut methods, &mut getters, &mut setters, &mut fields] {
        list.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| member_fullname_for_sort(ty, a).cmp(&member_fullname_for_sort(ty, b)))
        });
    }
    for member in methods.into_iter().chain(getters).chain(setters) {
        emit_method(out, ctx, ty, &member_fullname_for_sort(ty, member), member);
    }
    for member in fields {
        emit_field(out, ctx, ty, &member_fullname_for_sort(ty, member), member);
    }
}

fn member_fullname_for_sort(ty: &TypeDef, member: &Member) -> String {
    member.fullname(ty)
}

fn emit_package_members(out: &mut String, ctx: &RefContext<'_>, pkg: &PackageDef) {
    let mut methods: Vec<&Member> = pkg
        .members
        .iter()
        .filter(|m| m.kind != MemberKind::Field)
        .collect();
    let mut fields: Vec<&Member> = pkg
        .members
        .iter()
        .filter(|m| m.kind == MemberKind::Field)
        .collect();
    methods.sort_by(|a, b| {
        let group = |m: &Member| match m.kind {
            MemberKind::Getter => 1,
            MemberKind::Setter => 2,
            _ => 0,
        };
        group(a)
            .cmp(&group(b))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| package_member_fullname(pkg, a).cmp(&package_member_fullname(pkg, b)))
    });
    fields.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then_with(|| package_member_fullname(pkg, a).cmp(&package_member_fullname(pkg, b)))
    });
    // Package-level functions/vars have no owner type for resolution;
    // use an empty synthetic owner carrying the package name.
    let owner = TypeDef {
        name: String::new(),
        kind: TypeKind::Class,
        package: pkg.name.clone(),
        access: crate::asdoc::model::Access::Internal,
        is_final: false,
        is_dynamic: false,
        base: None,
        interfaces: Vec::new(),
        bases: Vec::new(),
        imports: Vec::new(),
        source_file: String::new(),
        metadata: Vec::new(),
        doc: crate::asdoc::model::DocComment::default(),
        members: Vec::new(),
    };
    for member in methods {
        emit_method(
            out,
            ctx,
            &owner,
            &package_member_fullname(pkg, member),
            member,
        );
    }
    for member in fields {
        emit_field(
            out,
            ctx,
            &owner,
            &package_member_fullname(pkg, member),
            member,
        );
    }
}

fn emit_method(
    out: &mut String,
    ctx: &RefContext<'_>,
    owner: &TypeDef,
    fullname: &str,
    member: &Member,
) {
    let mut attrs: Vec<(&str, String)> = vec![
        ("name", member.name.clone()),
        ("fullname", fullname.to_string()),
        ("isStatic", member.is_static.to_string()),
        ("isFinal", member.is_final.to_string()),
        ("isOverride", member.is_override.to_string()),
    ];
    let mut fallback = format!(
        "<method name='{}' fullname='{}' isStatic='{}' isFinal='{}' isOverride='{}' ",
        esc_attr(&member.name),
        esc_attr(fullname),
        member.is_static,
        member.is_final,
        member.is_override
    );
    if !member.params.is_empty() {
        let names: Vec<&str> = member.params.iter().map(|p| p.name.as_str()).collect();
        let types: Vec<String> = member
            .params
            .iter()
            .map(|p| {
                if p.rest {
                    "restParam".to_string()
                } else {
                    p.ty.as_deref()
                        .map_or_else(|| "*".to_string(), |ty| ctx.display(owner, ty))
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
        attrs.push(("param_names", names.join(";")));
        attrs.push(("param_types", types.join(";")));
        attrs.push(("param_defaults", defaults.join(";")));
        fallback.push_str(&format!(
            " param_names='{}' param_types='{}' param_defaults='{}'",
            esc_attr(&names.join(";")),
            esc_attr(&types.join(";")),
            esc_attr(&defaults.join(";"))
        ));
    }
    let result = member
        .ty
        .as_deref()
        .map_or_else(|| "*".to_string(), |ty| ctx.display(owner, ty));
    attrs.push(("result_type", result.clone()));
    fallback.push_str(&format!(" result_type='{}'>", esc_attr(&result)));
    out.push('\n');
    out.push_str(&crate::asdoc::xml_genco::open_or(
        "method", &attrs, fallback,
    ));
    emit_description(out, &member.doc);
    emit_tags(out, &member.doc);
    emit_metadata(out, &member.metadata, fullname);
    out.push_str("\n</method>");
}

fn emit_field(
    out: &mut String,
    ctx: &RefContext<'_>,
    owner: &TypeDef,
    fullname: &str,
    member: &Member,
) {
    let ty_text = member
        .ty
        .as_deref()
        .map_or_else(String::new, |ty| ctx.display(owner, ty));
    let mut attrs: Vec<(&str, String)> = vec![
        ("name", member.name.clone()),
        ("fullname", fullname.to_string()),
        ("type", ty_text.clone()),
        ("isStatic", member.is_static.to_string()),
        ("isConst", member.is_const.to_string()),
    ];
    let mut fallback = format!(
        "<field name='{}' fullname='{}' type='{}' isStatic='{}' isConst='{}' ",
        esc_attr(&member.name),
        esc_attr(fullname),
        esc_attr(&ty_text),
        member.is_static,
        member.is_const
    );
    if let Some(default) = &member.default {
        attrs.push(("defaultValue", xml_default(default).to_string()));
        fallback.push_str(&format!(
            "defaultValue='{}' ",
            esc_attr(xml_default(default))
        ));
    }
    fallback.push('>');
    out.push('\n');
    out.push_str(&crate::asdoc::xml_genco::open_or("field", &attrs, fallback));
    emit_description(out, &member.doc);
    emit_tags(out, &member.doc);
    emit_metadata(out, &member.metadata, fullname);
    out.push_str("\n</field>");
}

fn emit_description(out: &mut String, doc: &crate::asdoc::model::DocComment) {
    if !doc.description.is_empty() {
        append_tag(out, "description", &doc.description);
    }
}
