//! `.as` extraction: walk an `asc-frontend` program into the document
//! model. Only `public`-visible shape is interpreted from the AST;
//! access defaults to `internal` with no modifier (the reference warns
//! "scoped to the default namespace: …: internal" for those).

use asc_frontend::ast::{
    ClassDef, FunctionDef, Import, InterfaceDef, InterfaceMember, MetaData, PackageItem, Param,
    Program, StmtKind, TypeRef, VarDef,
};

use crate::asdoc::comment::{RawComment, doc_for_offset};
use crate::asdoc::model::{
    Access, DocComment, Document, Member, MemberKind, MetaArg, Metadata, NamespaceDef, PackageDef,
    TypeDef, TypeKind,
};

/// Attribute words that are not namespace qualifiers.
const MODIFIERS: &[&str] = &[
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "final",
    "override",
    "dynamic",
    "native",
    "const",
    "function",
    "get",
    "set",
];

/// Extract one `.as` source into (unmerged) packages. `source_file` is
/// recorded verbatim on each type (the reference `sourcefile` attr).
#[must_use]
pub fn extract_source(src: &str, source_file: &str, program: &Program) -> Document {
    let comments = crate::asdoc::comment::scan_doc_comments(src);
    let mut doc = Document::default();
    for package in &program.packages {
        let name = package.name.map_or_default(|n| n.to_string());
        let pkg_doc = doc_for_offset(src, &comments, package.span.offset).unwrap_or_default();
        let mut pkg = PackageDef {
            name: name.clone(),
            doc: pkg_doc,
            ..PackageDef::default()
        };
        let imports = collect_imports(package);
        for item in &package.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.kind {
                StmtKind::Class(def) => {
                    pkg.types.push(class_type(
                        src,
                        &comments,
                        &name,
                        source_file,
                        def,
                        &imports,
                    ));
                }
                StmtKind::Interface(def) => {
                    pkg.types.push(interface_type(
                        src,
                        &comments,
                        &name,
                        source_file,
                        def,
                        &imports,
                    ));
                }
                StmtKind::Function(fun) => {
                    if let Some(member) = function_member(src, &comments, fun, None) {
                        pkg.members.push(member);
                    }
                }
                StmtKind::Var(var) => {
                    pkg.members.extend(var_members(src, &comments, var));
                }
                StmtKind::NamespaceDef {
                    attrs,
                    name: ns_name,
                    span,
                    ..
                } => {
                    pkg.namespaces.push(NamespaceDef {
                        name: ns_name.to_string(),
                        access: access_from_attrs(attrs),
                        doc: doc_for_offset(src, &comments, span.offset).unwrap_or_default(),
                    });
                }
                _ => {}
            }
        }
        doc.packages.push(pkg);
    }
    // Script-style units (no package wrapper): top-level declarations
    // land in the default package.
    let mut default_pkg = PackageDef::default();
    for stmt in &program.statements {
        match &stmt.kind {
            StmtKind::Class(def) => {
                default_pkg
                    .types
                    .push(class_type(src, &comments, "", source_file, def, &[]));
            }
            StmtKind::Interface(def) => {
                default_pkg
                    .types
                    .push(interface_type(src, &comments, "", source_file, def, &[]));
            }
            StmtKind::Function(fun) => {
                if let Some(member) = function_member(src, &comments, fun, None) {
                    default_pkg.members.push(member);
                }
            }
            StmtKind::Var(var) => {
                default_pkg.members.extend(var_members(src, &comments, var));
            }
            _ => {}
        }
    }
    if !default_pkg.types.is_empty() || !default_pkg.members.is_empty() {
        doc.packages.push(default_pkg);
    }
    doc
}

/// Import paths in a package (`a.b.C`, `a.b.*`) in source order.
pub(crate) fn collect_imports(package: &asc_frontend::ast::Package) -> Vec<String> {
    package
        .items
        .iter()
        .filter_map(|item| match item {
            PackageItem::Import(Import { path, .. }) => Some(path.to_string()),
            PackageItem::Stmt(_) => None,
        })
        .collect()
}

fn class_type(
    src: &str,
    comments: &[RawComment],
    package: &str,
    source_file: &str,
    def: &ClassDef,
    imports: &[String],
) -> TypeDef {
    let mut members = Vec::new();
    for stmt in &def.members {
        match &stmt.kind {
            StmtKind::Function(fun) => {
                if let Some(member) = function_member(src, comments, fun, Some(&def.name)) {
                    members.push(member);
                }
            }
            StmtKind::Var(var) => members.extend(var_members(src, comments, var)),
            _ => {}
        }
    }
    TypeDef {
        name: def.name.to_string(),
        kind: TypeKind::Class,
        package: package.to_string(),
        access: access_from_attrs(&def.attrs),
        is_final: has_attr(&def.attrs, "final"),
        is_dynamic: has_attr(&def.attrs, "dynamic"),
        base: def.base.as_ref().map(type_name),
        interfaces: def.interfaces.iter().map(type_name).collect(),
        bases: Vec::new(),
        imports: imports.to_vec(),
        source_file: source_file.to_string(),
        metadata: metadata_of(&def.metadata),
        doc: doc_for_offset(src, comments, def.span.offset).unwrap_or_default(),
        members,
    }
}

fn interface_type(
    src: &str,
    comments: &[RawComment],
    package: &str,
    source_file: &str,
    def: &InterfaceDef,
    imports: &[String],
) -> TypeDef {
    let mut members = Vec::new();
    for member in &def.members {
        let InterfaceMember::Method {
            attrs,
            metadata,
            name,
            name_span,
            sig,
        } = member
        else {
            continue;
        };
        let Some(name) = name else {
            continue;
        };
        // Interface methods carry no span of their own; the name span is
        // the anchor (intervening `function` keyword is an identifier).
        let offset = name_span.map_or(usize::MAX, |span| span.offset);
        let mut doc = DocComment::default();
        if offset != usize::MAX {
            doc = doc_for_offset(src, comments, offset).unwrap_or_default();
        }
        let result = sig.return_type.as_ref().map(type_name);
        // Interface members are implicitly public when unqualified.
        let access = match access_from_attrs(attrs) {
            Access::Internal => Access::Public,
            other => other,
        };
        members.push(Member {
            name: name.to_string(),
            kind: MemberKind::Method,
            access,
            is_static: has_attr(attrs, "static"),
            is_final: has_attr(attrs, "final"),
            is_override: has_attr(attrs, "override"),
            is_const: false,
            ty: result,
            params: sig.params.iter().map(|p| param_of(src, p)).collect(),
            default: None,
            metadata: metadata_of(metadata),
            doc,
        });
    }
    TypeDef {
        name: def.name.to_string(),
        kind: TypeKind::Interface,
        package: package.to_string(),
        access: access_from_attrs(&def.attrs),
        is_final: has_attr(&def.attrs, "final"),
        is_dynamic: false,
        base: None,
        interfaces: Vec::new(),
        bases: def.bases.iter().map(type_name).collect(),
        imports: imports.to_vec(),
        source_file: source_file.to_string(),
        metadata: metadata_of(&def.metadata),
        doc: doc_for_offset(src, comments, def.span.offset).unwrap_or_default(),
        members,
    }
}

pub(crate) fn function_member(
    src: &str,
    comments: &[RawComment],
    fun: &FunctionDef,
    owner: Option<&str>,
) -> Option<Member> {
    let name = fun.name?.to_string();
    let kind = if fun.is_getter {
        MemberKind::Getter
    } else if fun.is_setter {
        MemberKind::Setter
    } else if owner == Some(name.as_str()) && fun.sig.return_type.is_none() {
        MemberKind::Constructor
    } else {
        MemberKind::Method
    };
    Some(Member {
        name,
        kind,
        access: access_from_attrs(&fun.attrs),
        is_static: has_attr(&fun.attrs, "static"),
        is_final: has_attr(&fun.attrs, "final"),
        is_override: has_attr(&fun.attrs, "override"),
        is_const: false,
        ty: fun.sig.return_type.as_ref().map(type_name),
        params: fun.sig.params.iter().map(|p| param_of(src, p)).collect(),
        default: None,
        metadata: metadata_of(&fun.metadata),
        doc: doc_for_offset(src, comments, fun.span.offset).unwrap_or_default(),
    })
}

pub(crate) fn var_members(src: &str, comments: &[RawComment], var: &VarDef) -> Vec<Member> {
    let doc = doc_for_offset(src, comments, var.span.offset).unwrap_or_default();
    var.bindings
        .iter()
        .map(|binding| Member {
            name: binding.name.to_string(),
            kind: MemberKind::Field,
            access: access_from_attrs(&var.attrs),
            is_static: has_attr(&var.attrs, "static"),
            is_final: has_attr(&var.attrs, "final"),
            is_override: false,
            is_const: var.is_const,
            ty: binding.ty.as_ref().map(type_name),
            params: Vec::new(),
            default: binding
                .init
                .as_ref()
                .map(|expr| source_text(src, expr.span.offset, expr.span.end())),
            metadata: metadata_of(&var.metadata),
            doc: doc.clone(),
        })
        .collect()
}

fn param_of(src: &str, param: &Param) -> crate::asdoc::model::Param {
    crate::asdoc::model::Param {
        name: param.name.to_string(),
        ty: param.ty.as_ref().map(type_name),
        rest: param.rest,
        default: param
            .default
            .as_ref()
            .map(|expr| source_text(src, expr.span.offset, expr.span.end())),
    }
}

fn source_text(src: &str, start: usize, end: usize) -> String {
    src.get(start..end.min(src.len()))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn type_name(ty: &TypeRef) -> String {
    ty.qualified()
}

fn has_attr(attrs: &asc_frontend::ast::Attrs, attr: &str) -> bool {
    attrs.has_word(attr)
}

/// Access from an attribute list: the first visibility word wins;
/// otherwise a non-modifier attribute is a user-namespace qualifier;
/// otherwise `internal` (the AS3 default for classes and members).
#[must_use]
pub fn access_from_attrs(attrs: &asc_frontend::ast::Attrs) -> Access {
    for attr in attrs.words() {
        match attr.as_str() {
            "public" => return Access::Public,
            "protected" => return Access::Protected,
            "private" => return Access::Private,
            "internal" => return Access::Internal,
            _ => {}
        }
    }
    for attr in attrs.words() {
        if !MODIFIERS.contains(&attr.as_str()) {
            return Access::Namespace(attr.as_str().to_string());
        }
    }
    Access::Internal
}

fn metadata_of(metadata: &[MetaData]) -> Vec<Metadata> {
    metadata
        .iter()
        .map(|meta| Metadata {
            name: meta.id.to_string(),
            args: meta
                .items
                .iter()
                .map(|item| MetaArg {
                    key: item.key.map(|k| k.to_string()),
                    value: item.value.clone(),
                })
                .collect(),
        })
        .collect()
}
