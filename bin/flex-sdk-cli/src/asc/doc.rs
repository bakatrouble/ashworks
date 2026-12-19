//! `.xml` doc output (`asc -doc`): `MetaDataEvaluator` walk +
//! `DocCommentNode.emit` shapes (`Compiler.java:244-288`,
//! `DocCommentNode.java:146-521`). Every annotatable definition
//! gets an entry (default doc comments for uncommented defs,
//! `Parser.java:404`): `<field>`/`<method>` immediately in walk
//! order, `<classRec>`/`<interfaceRec>` deferred after all member
//! entries, `<packageRec>` for commented packages, and the
//! namespace marker for namespace definitions.

use asc_frontend::ast::{
    Attrs, ClassDef, InterfaceDef, InterfaceMember, MetaData, PackageItem, Program, Stmt, StmtKind,
};

use crate::asc::doc_comment::{RawComment, doc_for_offset, scan_doc_comments};
use crate::asc::doc_elements::{
    accessor_suffix, class_debug_name, class_rec, element, field_element, interface_rec,
    literal_value, metadata_blocks, method_element, method_element_sig, ref_name, scope_name,
    scope_pkg,
};

/// One source unit contributing doc entries, in splice order
/// (includes first, main last; `ticket` is the script-program
/// ticket in `<file>$<ticket>:<name>` fullnames: main 0).
pub struct DocUnit {
    pub origin: String,
    pub text: String,
    pub program: Program,
    pub ticket: u32,
}

/// `.xml` doc content for the merged compile (`emit_doc_info`
/// early return in `Compiler.java:244-289`).
#[must_use]
pub fn doc_xml(units: &[DocUnit], file_name: &str) -> String {
    let mut immediates: Vec<String> = Vec::new();
    let mut deferred: Vec<String> = Vec::new();
    for unit in units {
        collect_unit(unit, file_name, &mut immediates, &mut deferred);
    }
    let mut out = String::from("<asdoc>\n\n");
    for entry in immediates.iter().chain(&deferred) {
        out.push_str(entry);
    }
    out.push_str("</asdoc>\n");
    out
}

fn collect_unit(
    unit: &DocUnit,
    file_name: &str,
    immediates: &mut Vec<String>,
    deferred: &mut Vec<String>,
) {
    let comments = scan_doc_comments(&unit.text);
    // Top-level entries (packages and script statements) merge in
    // source order by span offset.
    let mut tops: Vec<(usize, TopEntry<'_>)> = Vec::new();
    for pkg in &unit.program.packages {
        tops.push((pkg.span.offset, TopEntry::Package(pkg)));
    }
    for stmt in &unit.program.statements {
        if let Some(offset) = stmt_span_offset(stmt) {
            tops.push((offset, TopEntry::Stmt(stmt)));
        }
    }
    tops.sort_by_key(|(offset, _)| *offset);
    let mut top_namespaces: Vec<String> = Vec::new();
    for (_, top) in tops {
        match top {
            TopEntry::Package(pkg) => {
                let pkg_name = pkg.name.as_deref().unwrap_or("");
                if let Some(body) = attached(&unit.text, &comments, pkg.span.offset) {
                    let rec_name = format!("{pkg_name}.null");
                    immediates.push(element(
                        "packageRec",
                        &[("name", &rec_name), ("fullname", &rec_name)],
                        &body,
                    ));
                }
                let items: Vec<&Stmt> = pkg
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        PackageItem::Stmt(stmt) => Some(stmt.as_ref()),
                        PackageItem::Import(_) => None,
                    })
                    .collect();
                let mut namespaces = Vec::new();
                walk_container(
                    &unit.text,
                    &comments,
                    Scope::Package(pkg_name),
                    unit,
                    file_name,
                    &items,
                    immediates,
                    deferred,
                    &mut namespaces,
                );
                immediates.extend(namespaces);
            }
            TopEntry::Stmt(stmt) => {
                if matches!(&stmt.kind, StmtKind::NamespaceDef { .. }) {
                    top_namespaces.push(namespace_entry(&unit.text, &comments, stmt));
                } else {
                    walk_stmt(
                        &unit.text,
                        &comments,
                        Scope::Script,
                        unit,
                        file_name,
                        stmt,
                        immediates,
                        deferred,
                    );
                }
            }
        }
    }
    immediates.extend(top_namespaces);
}

enum TopEntry<'a> {
    Package(&'a asc_frontend::ast::Package),
    Stmt(&'a Stmt),
}

#[derive(Clone, Copy)]
pub(crate) enum Scope<'a> {
    Script,
    Package(&'a str),
}

fn attached(text: &str, comments: &[RawComment], offset: usize) -> Option<String> {
    doc_for_offset(text, comments, offset)
}

fn body_for(
    text: &str,
    comments: &[RawComment],
    offset: usize,
    metadata: &[MetaData],
    owner: &str,
) -> String {
    let mut body = attached(text, comments, offset).unwrap_or_default();
    body.push_str(&metadata_blocks(metadata, owner));
    body
}

#[expect(
    clippy::too_many_arguments,
    reason = "one container walk shares the doc context tuple"
)]
fn walk_container(
    text: &str,
    comments: &[RawComment],
    scope: Scope<'_>,
    unit: &DocUnit,
    file_name: &str,
    items: &[&Stmt],
    immediates: &mut Vec<String>,
    deferred: &mut Vec<String>,
    namespaces: &mut Vec<String>,
) {
    let mut sorted: Vec<&Stmt> = items.to_vec();
    sorted.sort_by_key(|stmt| stmt_span_offset(stmt).unwrap_or(usize::MAX));
    for stmt in sorted {
        if matches!(&stmt.kind, StmtKind::NamespaceDef { .. }) {
            namespaces.push(namespace_entry(text, comments, stmt));
        } else {
            walk_stmt(
                text, comments, scope, unit, file_name, stmt, immediates, deferred,
            );
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one statement walk shares the doc context tuple"
)]
fn walk_stmt(
    text: &str,
    comments: &[RawComment],
    scope: Scope<'_>,
    unit: &DocUnit,
    file_name: &str,
    stmt: &Stmt,
    immediates: &mut Vec<String>,
    deferred: &mut Vec<String>,
) {
    match &stmt.kind {
        StmtKind::Var(def) => {
            if let Some(binding) = def.bindings.first() {
                let fullname = scope_name(scope, unit, file_name, &binding.name);
                let ty = binding.ty.as_ref().map_or_else(String::new, ref_name);
                let default = binding.init.as_ref().map(literal_value);
                let body = body_for(text, comments, def.span.offset, &def.metadata, &fullname);
                immediates.push(field_element(
                    &binding.name,
                    &fullname,
                    &ty,
                    has_attr(&def.attrs, "static"),
                    def.is_const,
                    default.as_deref(),
                    &body,
                ));
            }
        }
        StmtKind::Function(def) => {
            if let Some(name) = &def.name {
                let fullname = scope_name(scope, unit, file_name, name);
                let body = body_for(text, comments, def.span.offset, &def.metadata, &fullname);
                immediates.push(method_element(def, name, &fullname, &body));
            }
        }
        StmtKind::Class(def) => collect_class(
            text, comments, scope, unit, file_name, def, immediates, deferred,
        ),
        StmtKind::Interface(def) => collect_interface(
            text, comments, scope, unit, file_name, def, immediates, deferred,
        ),
        _ => {}
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one class walk shares the doc context tuple"
)]
fn collect_class(
    text: &str,
    comments: &[RawComment],
    scope: Scope<'_>,
    unit: &DocUnit,
    file_name: &str,
    def: &ClassDef,
    immediates: &mut Vec<String>,
    deferred: &mut Vec<String>,
) {
    let class_debug = class_debug_name(scope, &def.name);
    for member in &def.members {
        match &member.kind {
            StmtKind::Var(vdef) => {
                if let Some(binding) = vdef.bindings.first() {
                    let fullname = format!("{class_debug}/{}", binding.name);
                    let ty = binding.ty.as_ref().map_or_else(String::new, ref_name);
                    let default = binding.init.as_ref().map(literal_value);
                    let body =
                        body_for(text, comments, vdef.span.offset, &vdef.metadata, &fullname);
                    immediates.push(field_element(
                        &binding.name,
                        &fullname,
                        &ty,
                        has_attr(&vdef.attrs, "static"),
                        vdef.is_const,
                        default.as_deref(),
                        &body,
                    ));
                }
            }
            StmtKind::Function(fdef) => {
                if let Some(name) = &fdef.name {
                    let fullname = format!("{class_debug}/{}{}", name, accessor_suffix(fdef));
                    let body =
                        body_for(text, comments, fdef.span.offset, &fdef.metadata, &fullname);
                    immediates.push(method_element(fdef, name, &fullname, &body));
                }
            }
            _ => {}
        }
    }
    let _ = file_name;
    let body = body_for(text, comments, def.span.offset, &def.metadata, &class_debug);
    deferred.push(class_rec(scope_pkg(scope), unit, def, &class_debug, &body));
}

#[expect(
    clippy::too_many_arguments,
    reason = "one interface walk shares the doc context tuple"
)]
fn collect_interface(
    text: &str,
    comments: &[RawComment],
    scope: Scope<'_>,
    unit: &DocUnit,
    file_name: &str,
    def: &InterfaceDef,
    immediates: &mut Vec<String>,
    deferred: &mut Vec<String>,
) {
    let class_debug = class_debug_name(scope, &def.name);
    for member in &def.members {
        if let InterfaceMember::Method {
            attrs,
            metadata,
            name: Some(name),
            name_span,
            sig,
        } = member
        {
            let suffix = if attrs.has_modifier(asc_frontend::ast::Modifiers::GET) {
                "/get"
            } else if attrs.has_modifier(asc_frontend::ast::Modifiers::SET) {
                "/set"
            } else {
                ""
            };
            let fullname = format!("{class_debug}/{class_debug}:{name}{suffix}");
            let offset = name_span.map_or(def.span.offset, |s| s.offset);
            let body = body_for(text, comments, offset, metadata, &fullname);
            immediates.push(method_element_sig(name, &fullname, attrs, sig, &body));
        }
    }
    let _ = file_name;
    let body = body_for(text, comments, def.span.offset, &def.metadata, &class_debug);
    deferred.push(interface_rec(
        scope_pkg(scope),
        unit,
        def,
        &class_debug,
        &body,
    ));
}

fn namespace_entry(text: &str, comments: &[RawComment], stmt: &Stmt) -> String {
    let doctext = stmt_span_offset(stmt)
        .and_then(|offset| attached(text, comments, offset))
        .unwrap_or_default();
    format!("{doctext}<!-- Namespace comments not supported yet: -->\n")
}

fn stmt_span_offset(stmt: &Stmt) -> Option<usize> {
    match &stmt.kind {
        StmtKind::Var(def) => Some(def.span.offset),
        StmtKind::Function(def) => Some(def.span.offset),
        StmtKind::Class(def) => Some(def.span.offset),
        StmtKind::Interface(def) => Some(def.span.offset),
        StmtKind::NamespaceDef { span, .. } => Some(span.offset),
        _ => None,
    }
}

pub(crate) fn has_attr(attrs: &Attrs, name: &str) -> bool {
    attrs.has_word(name)
}

/// Doc units for one filespec compile, in splice order
/// (includes ticketed 1.., main 0).
#[must_use]
pub fn units_for(
    included: &[crate::asc::compile::Included],
    display: &str,
    text: &str,
    main_program: &Program,
) -> Vec<DocUnit> {
    let mut units: Vec<DocUnit> = Vec::new();
    for (i, (spec, inc_text, program)) in included.iter().enumerate() {
        if let Some(program) = program {
            units.push(DocUnit {
                origin: spec.clone(),
                text: inc_text.clone(),
                program: program.clone(),
                ticket: u32::try_from(i + 1).unwrap_or(u32::MAX),
            });
        }
    }
    units.push(DocUnit {
        origin: display.to_string(),
        text: text.to_string(),
        program: main_program.clone(),
        ticket: 0,
    });
    units
}
