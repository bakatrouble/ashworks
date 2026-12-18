//! Index, summary and package pages.

use super::{HtmlOptions, esc, first_line, page, paragraphs, tags_html, type_href};
use crate::asdoc::model::{Access, Document, Member, MemberKind, PackageDef, TypeDef};

pub(super) fn index_page(
    doc: &Document,
    types: &[(&PackageDef, &TypeDef)],
    opts: &HtmlOptions,
) -> String {
    let mut body = format!("<h1>{}</h1>\n", esc(opts.title()));
    if !opts.main_title.is_empty() {
        body.push_str(&format!("<p>{}</p>\n", esc(&opts.main_title)));
    }
    body.push_str("<h2>All Packages</h2><ul>\n");
    for pkg in &doc.packages {
        if pkg.types.is_empty() && pkg.members.is_empty() && pkg.namespaces.is_empty() {
            continue;
        }
        let label = if pkg.name.is_empty() {
            "(default package)"
        } else {
            &pkg.name
        };
        body.push_str(&format!(
            "<li><a href=\"{}\">{}</a> {}</li>\n",
            esc(&package_href(&pkg.name)),
            esc(label),
            esc(first_line(&pkg.doc.description))
        ));
    }
    body.push_str("</ul>\n<h2>All Classes</h2><ul>\n");
    for (pkg, ty) in types {
        body.push_str(&format!(
            "<li><a href=\"{}\">{}</a> {} {}</li>\n",
            esc(&type_href(&pkg.name, ty)),
            esc(&ty.dotted()),
            esc(ty.kind.as_str()),
            esc(first_line(&ty.doc.description))
        ));
    }
    body.push_str("</ul>\n");
    page(opts.title(), &body, opts)
}

pub(super) fn package_href(package: &str) -> String {
    if package.is_empty() {
        "package-detail.html".to_string()
    } else {
        format!("{}/package-detail.html", package.replace('.', "/"))
    }
}

pub(super) fn class_summary_page(types: &[(&PackageDef, &TypeDef)], opts: &HtmlOptions) -> String {
    let mut body = format!(
        "<h1>All Classes</h1>\n<p>{}</p>\n<table>\n<tr><th>Class</th><th>Package</th><th>Description</th></tr>\n",
        esc(opts.title())
    );
    for (pkg, ty) in types {
        body.push_str(&format!(
            "<tr><td><a href=\"{}\">{}</a></td><td>{}</td><td>{}</td></tr>\n",
            esc(&type_href(&pkg.name, ty)),
            esc(&ty.name),
            esc(&pkg.name),
            esc(first_line(&ty.doc.description))
        ));
    }
    body.push_str("</table>\n");
    page(&format!("{} - All Classes", opts.title()), &body, opts)
}

pub(super) fn package_summary_page(doc: &Document, opts: &HtmlOptions) -> String {
    let mut body = format!(
        "<h1>All Packages</h1>\n<p>{}</p>\n<table>\n<tr><th>Package</th><th>Description</th></tr>\n",
        esc(opts.title())
    );
    for pkg in &doc.packages {
        if pkg.types.is_empty() && pkg.members.is_empty() && pkg.namespaces.is_empty() {
            continue;
        }
        let label = if pkg.name.is_empty() {
            "(default package)"
        } else {
            &pkg.name
        };
        body.push_str(&format!(
            "<tr><td><a href=\"{}\">{}</a></td><td>{}</td></tr>\n",
            esc(&package_href(&pkg.name)),
            esc(label),
            esc(first_line(&pkg.doc.description))
        ));
    }
    body.push_str("</table>\n");
    page(&format!("{} - All Packages", opts.title()), &body, opts)
}

pub(super) fn package_page(pkg: &PackageDef, opts: &HtmlOptions) -> String {
    let label = if pkg.name.is_empty() {
        "(default package)"
    } else {
        &pkg.name
    };
    let mut body = format!("<h1>Package {}</h1>\n", esc(label));
    let description = pkg
        .description_override
        .as_deref()
        .unwrap_or(&pkg.doc.description);
    body.push_str(&paragraphs(description));
    body.push_str(&tags_html(&pkg.doc));
    let types: Vec<&TypeDef> = pkg.types.iter().filter(|ty| ty.is_public()).collect();
    if !types.is_empty() {
        body.push_str("<h2>Classes</h2><table>\n<tr><th>Class</th><th>Description</th></tr>\n");
        for ty in types {
            body.push_str(&format!(
                "<tr><td><a href=\"{}.html\">{}</a></td><td>{}</td></tr>\n",
                esc(&ty.name),
                esc(&ty.name),
                esc(first_line(&ty.doc.description))
            ));
        }
        body.push_str("</table>\n");
    }
    let pub_fns: Vec<Member> = pkg
        .members
        .iter()
        .filter(|m| {
            m.kind != MemberKind::Field && m.access == Access::Public && !m.doc.is_private()
        })
        .cloned()
        .collect();
    let pub_props: Vec<Member> = pkg
        .members
        .iter()
        .filter(|m| {
            m.kind == MemberKind::Field && m.access == Access::Public && !m.doc.is_private()
        })
        .cloned()
        .collect();
    body.push_str(&super::type_page::members_section(
        "Functions",
        &pub_fns,
        Access::Public,
    ));
    body.push_str(&super::type_page::members_section(
        "Properties",
        &pub_props,
        Access::Public,
    ));
    if !pkg.namespaces.is_empty() {
        body.push_str("<h2>Namespaces</h2><ul>\n");
        for ns in &pkg.namespaces {
            body.push_str(&format!(
                "<li>{} {}</li>\n",
                esc(ns.access.as_str()),
                esc(&ns.name)
            ));
        }
        body.push_str("</ul>\n");
    }
    page(&format!("{} - {}", opts.title(), label), &body, opts)
}
