//! Per-type pages: property/method sections and member detail.

use super::{HtmlOptions, capitalize, esc, first_line, metadata_text, page, paragraphs, tags_html};
use crate::asdoc::model::{Access, Member, MemberKind, TypeDef};

pub(super) fn type_page(ty: &TypeDef, opts: &HtmlOptions) -> String {
    let back = "../".repeat(ty.package.split('.').filter(|s| !s.is_empty()).count());
    let mut body = format!(
        "<p><a href=\"{}package-summary.html\">All Packages</a> | <a href=\"{}class-summary.html\">All Classes</a></p>\n",
        esc(&back),
        esc(&back)
    );
    body.push_str(&format!("<h1>{}</h1>\n", esc(&ty.dotted())));
    body.push_str(&format!("<p>{}</p>\n", esc(&signature_line(ty))));
    body.push_str(&paragraphs(&ty.doc.description));
    body.push_str(&tags_html(&ty.doc));
    if !ty.metadata.is_empty() {
        body.push_str("<h2>Metadata</h2><ul>\n");
        for meta in &ty.metadata {
            body.push_str(&format!("<li>{}</li>\n", esc(&metadata_text(meta))));
        }
        body.push_str("</ul>\n");
    }
    for access in [Access::Public, Access::Protected] {
        let word = access.as_str();
        body.push_str(&property_section(ty, &access));
        body.push_str(&format!("<!-- {word} methods -->\n"));
        body.push_str(&members_section(
            &format!("{word} Methods"),
            &visible_methods(ty, &access),
            access.clone(),
        ));
    }
    body.push_str(&detail_sections(ty));
    page(&ty.dotted(), &body, opts)
}

fn visible_methods(ty: &TypeDef, access: &Access) -> Vec<Member> {
    ty.members
        .iter()
        .filter(|m| m.kind == MemberKind::Method && &m.access == access && !m.doc.is_private())
        .cloned()
        .collect()
}

fn property_section(ty: &TypeDef, access: &Access) -> String {
    let word = access.as_str();
    let cap = capitalize(word);
    let mut entries: Vec<String> = Vec::new();
    let mut fields: Vec<&Member> = ty
        .members
        .iter()
        .filter(|m| {
            m.kind == MemberKind::Field && m.is_const && &m.access == access && !m.doc.is_private()
        })
        .collect();
    fields.sort_by(|a, b| a.name.cmp(&b.name));
    let mut const_rows = String::new();
    for field in &fields {
        const_rows.push_str(&format!(
            "<li><a href=\"#{}\">{} : {}</a>{} {}</li>\n",
            esc(&field.name),
            esc(&field.name),
            esc(field.ty.as_deref().unwrap_or("*")),
            if field.is_static { " [static]" } else { "" },
            esc(first_line(&field.doc.description))
        ));
    }
    let mut props: Vec<&Member> = ty
        .members
        .iter()
        .filter(|m| {
            m.kind == MemberKind::Field && !m.is_const && &m.access == access && !m.doc.is_private()
        })
        .collect();
    props.sort_by(|a, b| a.name.cmp(&b.name));
    for field in &props {
        entries.push(format!(
            "<li><a href=\"#{}\">{} : {}</a>{} {}</li>\n",
            esc(&field.name),
            esc(&field.name),
            esc(field.ty.as_deref().unwrap_or("*")),
            if field.is_static { " [static]" } else { "" },
            esc(first_line(&field.doc.description))
        ));
    }
    // Accessor groups (getter/setter pairs collapse to one property).
    let mut names: Vec<&str> = ty
        .members
        .iter()
        .filter(|m| m.is_accessor() && &m.access == access && !m.doc.is_private())
        .map(|m| m.name.as_str())
        .collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let group: Vec<&Member> = ty
            .members
            .iter()
            .filter(|m| m.is_accessor() && m.name == name && &m.access == access)
            .collect();
        let ty_text = group
            .iter()
            .find(|m| m.kind == MemberKind::Getter)
            .and_then(|m| m.ty.as_deref())
            .unwrap_or("*");
        let desc = group
            .iter()
            .find(|m| !m.doc.description.is_empty())
            .map_or("", |m| first_line(&m.doc.description));
        entries.push(format!(
            "<li><a href=\"#{}\">{} : {}</a> {}</li>\n",
            esc(name),
            esc(name),
            esc(ty_text),
            esc(desc)
        ));
    }
    let mut out = String::new();
    if !entries.is_empty() {
        out.push_str(&format!(
            "<h2>{cap} Properties</h2><ul>\n{} </ul>\n",
            entries.concat()
        ));
    }
    if !const_rows.is_empty() {
        out.push_str(&format!(
            "<h2>{cap} Constants</h2><ul>\n{const_rows}</ul>\n"
        ));
    }
    out
}

pub(super) fn members_section(title: &str, members: &[Member], _access: Access) -> String {
    if members.is_empty() {
        return String::new();
    }
    let mut sorted: Vec<&Member> = members.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut out = format!("<h2>{}</h2><ul>\n", esc(&capitalize(title)));
    for member in sorted {
        out.push_str(&format!(
            "<li><a href=\"#{}\">{}</a>{} {}</li>\n",
            esc(&member.name),
            esc(&member_signature(member)),
            if member.is_static { " [static]" } else { "" },
            esc(first_line(&member.doc.description))
        ));
    }
    out.push_str("</ul>\n");
    out
}

fn detail_sections(ty: &TypeDef) -> String {
    let mut out = String::new();
    let visible: Vec<&Member> = ty.members.iter().filter(|m| !m.doc.is_private()).collect();
    let mut sorted: Vec<&Member> = visible.clone();
    sorted.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then_with(|| a.kind.as_str().cmp(b.kind.as_str()))
    });
    let mut any = false;
    for member in &sorted {
        if !matches!(member.access, Access::Public | Access::Protected)
            && member.kind == MemberKind::Constructor
        {
            // Synthetic MXML constructors are public; keep the branch simple.
        }
        if !matches!(member.access, Access::Public | Access::Protected) {
            continue;
        }
        if !any {
            out.push_str("<h2>Detail</h2>\n");
            any = true;
        }
        out.push_str(&member_detail(member));
    }
    out
}

fn member_detail(member: &Member) -> String {
    let mut out = format!(
        "<a name=\"{}\"></a><h3>{}</h3><p><code>{}</code></p>\n",
        esc(&member.name),
        esc(&member.name),
        esc(&member_signature(member))
    );
    out.push_str(&paragraphs(&member.doc.description));
    if !member.metadata.is_empty() {
        out.push_str("<p>Metadata: ");
        let items: Vec<String> = member.metadata.iter().map(metadata_text).collect();
        out.push_str(&esc(&items.join(", ")));
        out.push_str("</p>\n");
    }
    if !member.params.is_empty() {
        out.push_str("<p>Parameters:</p><ul>\n");
        for param in &member.params {
            let desc = member
                .doc
                .param_description(&param.name)
                .unwrap_or_default();
            out.push_str(&format!(
                "<li><code>{}{}</code> {}</li>\n",
                esc(&param.name),
                match &param.ty {
                    Some(ty) => format!(": {}", esc(ty)),
                    None => String::new(),
                },
                esc(&desc)
            ));
        }
        out.push_str("</ul>\n");
    }
    if let Some(ret) = member.doc.tag("return") {
        out.push_str(&format!("<p>Returns: {}</p>\n", esc(ret)));
    }
    out.push_str(&tags_html(&member.doc));
    out
}

fn signature_line(ty: &TypeDef) -> String {
    let mut parts = vec![ty.access.as_str().to_string()];
    if ty.is_final {
        parts.push("final".to_string());
    }
    if ty.is_dynamic {
        parts.push("dynamic".to_string());
    }
    parts.push(ty.kind.as_str().to_string());
    parts.push(ty.name.clone());
    if let Some(base) = &ty.base {
        parts.push(format!("extends {base}"));
    }
    if !ty.interfaces.is_empty() {
        parts.push(format!("implements {}", ty.interfaces.join(", ")));
    }
    if !ty.bases.is_empty() {
        parts.push(format!("extends {}", ty.bases.join(", ")));
    }
    parts.join(" ")
}

fn member_signature(member: &Member) -> String {
    match member.kind {
        MemberKind::Field => {
            let kw = if member.is_const { "const" } else { "var" };
            let mut sig = format!(
                "{} {} {}:{}",
                member.access.as_str(),
                kw,
                member.name,
                member.ty.as_deref().unwrap_or("*")
            );
            if member.is_static {
                sig = format!(
                    "{} static {}",
                    member.access.as_str(),
                    &sig[member.access.as_str().len() + 1..]
                );
            }
            if let Some(default) = &member.default {
                sig.push_str(&format!(" = {default}"));
            }
            sig
        }
        MemberKind::Getter => format!(
            "{} function get {}():{}",
            member.access.as_str(),
            member.name,
            member.ty.as_deref().unwrap_or("*")
        ),
        MemberKind::Setter => {
            let param = member.params.first();
            let (pname, pty) = param.map_or(("value", "*"), |p| {
                (p.name.as_str(), p.ty.as_deref().unwrap_or("*"))
            });
            format!(
                "{} function set {}({}:{})",
                member.access.as_str(),
                member.name,
                pname,
                pty
            )
        }
        MemberKind::Method | MemberKind::Constructor => {
            let params: Vec<String> = member
                .params
                .iter()
                .map(|p| {
                    let dots = if p.rest { "..." } else { "" };
                    let ty = p.ty.as_deref().unwrap_or("*");
                    let mut s = format!("{dots}{}: {ty}", p.name);
                    if let Some(default) = &p.default {
                        s.push_str(&format!(" = {default}"));
                    }
                    s
                })
                .collect();
            let mut sig = format!(
                "{} function {}({})",
                member.access.as_str(),
                member.name,
                params.join(", ")
            );
            if member.kind == MemberKind::Method
                && let Some(ty) = &member.ty
            {
                sig.push_str(&format!(":{ty}"));
            }
            sig
        }
    }
}
