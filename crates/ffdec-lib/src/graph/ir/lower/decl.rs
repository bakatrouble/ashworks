// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declaration lowering: script directives, classes,
//! interfaces and methods from the IR `As3*` statement forms.
//! Header texts (modifiers, names, parameter types/defaults,
//! metadata arguments) are the converter's rendered strings;
//! they map onto structured asc forms where they reparse
//! identically and stay raw where they do not.

use ash_ast::as3::ast::{self as ast, UNNUMBERED_NODE};
use ash_ids::Symbol;

use super::Lower;
use super::names;
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::graph::ir::names::PrintCtx;
use crate::graph::ir::{As3Metadata, As3MethodKind, As3Param, ConvertedAs3Method, Stmt};
use ash_asc_parser::lexer::string::decode_string_escapes;

/// Modifier words text to structured attrs (source order kept;
/// a `§§namespace("…")` word round-trips through the join).
pub(super) fn attrs_of(modifiers: &str) -> ast::Attrs {
    ast::Attrs::from_words(modifiers.split_whitespace().map(Symbol::intern))
}

/// One rendered metadata argument (`"v"` or `key="v"`) to a
/// `MetaItem` with the decoded value string.
fn meta_item(arg: &str) -> ast::MetaItem {
    let unquote = |text: &str| -> String {
        match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
            Some(inner) => decode_string_escapes(inner).into_owned(),
            None => text.to_string(),
        }
    };
    if arg.starts_with('"') {
        return ast::MetaItem {
            key: None,
            value: unquote(arg),
        };
    }
    match arg.split_once('=') {
        Some((key, value)) => ast::MetaItem {
            key: Some(Symbol::intern(key.trim())),
            value: unquote(value.trim()),
        },
        None => ast::MetaItem {
            key: None,
            value: unquote(arg),
        },
    }
}

/// Rendered metadata entries to asc metadata (source order,
/// matching the token printer's wrapped print order).
pub(super) fn metadata_of(entries: &[As3Metadata]) -> Vec<ast::MetaData> {
    entries
        .iter()
        .map(|entry| ast::MetaData {
            id: Symbol::intern(&entry.name),
            items: entry.args.iter().map(|arg| meta_item(arg)).collect(),
            span: ash_ast::as3::Span::ZERO,
        })
        .collect()
}

/// Rendered parameters to asc parameters (rest `... name`
/// spellings become rest parameters; defaults stay raw text).
fn params_of(parameters: &[As3Param]) -> Vec<ast::Param> {
    parameters
        .iter()
        .map(|param| {
            let (rest, name) = match param.name.strip_prefix("...") {
                Some(rest) => (true, rest.trim()),
                None => (false, param.name.as_ref()),
            };
            ast::Param::new(Symbol::intern(name))
                .with_type(param.ty.as_deref().map(names::type_ref))
                .with_default(param.default.as_deref().map(|d| {
                    names::parsed_expr(d).unwrap_or_else(|| {
                        ast::Expr::spanless(ast::ExprKind::Placeholder(d.to_string()))
                    })
                }))
                .with_rest_parameter(rest)
        })
        .collect()
}

/// Arguments for [`method_stmt`].
pub(super) struct MethodStmtInputs<'a> {
    pub modifiers: &'a str,
    pub name: &'a str,
    pub kind: As3MethodKind,
    pub parameters: &'a [As3Param],
    pub return_type: Option<&'a str>,
    pub body: Option<&'a ConvertedAs3Method>,
    pub metadata: &'a [As3Metadata],
}

impl Lower<'_> {
    /// Naming context for one converted method body (the token
    /// printer's per-body resolution: raw register names
    /// re-resolved against the used-deobfuscations base set).
    fn method_ctx(&self, body: &ConvertedAs3Method) -> PrintCtx {
        let mut ctx = self.ctx().clone();
        let mut reg_names = std::collections::HashMap::with_capacity(body.reg_names.len());
        for (reg, name) in &body.reg_names {
            let mut used = body.used_deobfuscations.clone();
            let resolved = print_identifier(None, &mut used, true, name, &[]);
            reg_names.insert(*reg, resolved);
        }
        ctx.reg_names = reg_names;
        ctx.fully_qualified_names
            .clone_from(&body.fully_qualified_names);
        ctx.temp_declarations
            .extend(body.body.temp_declarations.iter().copied());
        ctx
    }

    /// Lowered statements of one converted method body under
    /// its own naming context.
    pub(super) fn method_stmts(&self, body: &ConvertedAs3Method) -> Vec<ast::Stmt> {
        let ctx = self.method_ctx(body);
        Lower::new(&ctx).stmts(&body.body.stmts)
    }

    /// Prefix lines (SWF/embed metadata) as statements. The
    /// asc `Comment` kind prints its text verbatim with no
    /// trailing `;`, which is exactly the raw-line shape.
    pub(super) fn prefix_stmts(lines: &[std::rc::Rc<str>]) -> Vec<ast::Stmt> {
        lines
            .iter()
            .map(|line| ast::Stmt::new(ast::StmtKind::Comment(line.to_string())))
            .collect()
    }

    /// `import a.b.C;` / wildcard imports.
    pub(super) fn import_stmt(name: &str) -> ast::Stmt {
        ast::Stmt::new(ast::StmtKind::Import(ast::Import::new(
            ast::ImportPath::parse(name),
        )))
    }

    /// `use namespace N;`.
    pub(super) fn use_namespace_stmt(name: &str) -> ast::Stmt {
        ast::Stmt::new(ast::StmtKind::UseNamespace {
            name: Symbol::intern(name),
            span: ash_ast::as3::Span::ZERO,
        })
    }

    /// `use <pragma>;` parsed into structured pragma items
    /// (`None` for unparseable texts).
    pub(super) fn use_pragma_opt(text: &str) -> Option<ast::Stmt> {
        pragma_items(text).map(|items| ast::Stmt::new(ast::StmtKind::UsePragma(items)))
    }

    /// `use <pragma>;` statement (raw fallback for
    /// unparseable texts).
    pub(super) fn use_pragma_stmt(whole: &Stmt, text: &str) -> ast::Stmt {
        let _ = whole;
        match Self::use_pragma_opt(text) {
            Some(stmt) => stmt,
            None => ast::Stmt::new(ast::StmtKind::Placeholder(format!("use {text};"))),
        }
    }

    /// Script-pack package (`As3Package`): imports first,
    /// then use/pragma directives, then the lowered body.
    pub(super) fn as3_package_stmt(&self, whole: &Stmt) -> ast::Package {
        let Stmt::As3Package {
            name,
            imports,
            use_names,
            pragma,
            body,
        } = whole
        else {
            return ast::Package::new(None, Vec::new());
        };
        let mut items: Vec<ast::PackageItem> = Vec::new();
        for import in imports {
            items.push(ast::PackageItem::Import(ast::Import::new(
                ast::ImportPath::parse(import),
            )));
        }
        for use_name in use_names {
            items.push(ast::PackageItem::Stmt(Box::new(Self::use_namespace_stmt(
                use_name,
            ))));
        }
        if let Some(pragma) = pragma {
            let stmt = Self::use_pragma_opt(pragma).unwrap_or_else(|| {
                ast::Stmt::new(ast::StmtKind::Placeholder(format!("use {pragma}")))
            });
            items.push(ast::PackageItem::Stmt(Box::new(stmt)));
        }
        items.extend(
            self.stmts(body)
                .into_iter()
                .map(|stmt| ast::PackageItem::Stmt(Box::new(stmt))),
        );
        ast::Package::new((!name.is_empty()).then(|| Symbol::intern(name)), items)
    }

    /// Finish-pass package grouping (`Package`).
    pub(super) fn package_stmt(&self, whole: &Stmt) -> ast::Package {
        let Stmt::Package { name, body } = whole else {
            return ast::Package::new(None, Vec::new());
        };
        ast::Package::new(
            (!name.is_empty()).then(|| Symbol::intern(name)),
            self.stmts(body)
                .into_iter()
                .map(|stmt| ast::PackageItem::Stmt(Box::new(stmt)))
                .collect(),
        )
    }

    /// Class declaration (prefix lines are spliced by the
    /// statement-list lowering, not here).
    pub(super) fn class_stmt(
        &self,
        modifiers: &str,
        name: &str,
        extends: Option<&str>,
        interfaces: &[std::rc::Rc<str>],
        members: &[Stmt],
        metadata: &[As3Metadata],
    ) -> ast::Stmt {
        ast::Stmt::new(ast::StmtKind::Class(
            ast::ClassDef::new(Symbol::intern(name), self.stmts(members))
                .with_attrs(attrs_of(modifiers))
                .with_metadata(metadata_of(metadata))
                .with_base(extends.map(names::type_ref))
                .with_interfaces(interfaces.iter().map(|i| names::type_ref(i)).collect()),
        ))
    }

    /// Interface declaration (signature-only method members;
    /// raw fallback when a member has no interface shape).
    pub(super) fn interface_stmt(
        &self,
        _whole: &Stmt,
        modifiers: &str,
        name: &str,
        supers: &[std::rc::Rc<str>],
        members: &[Stmt],
        metadata: &[As3Metadata],
    ) -> ast::Stmt {
        let mut lowered: Vec<ast::InterfaceMember> = Vec::with_capacity(members.len());
        for member in members {
            match member {
                Stmt::As3Method {
                    modifiers: m_mods,
                    name: m_name,
                    kind,
                    parameters,
                    return_type,
                    body: None,
                    metadata: m_metadata,
                } => {
                    let member_name = (!m_name.is_empty()).then(|| Symbol::intern(m_name));
                    lowered.push(ast::InterfaceMember::Method {
                        id: UNNUMBERED_NODE,
                        attrs: attrs_of(m_mods),
                        metadata: metadata_of(m_metadata),
                        name: member_name,
                        name_span: None,
                        sig: Box::new(ast::FunctionSig::new(
                            params_of(parameters),
                            return_type.as_deref().map(names::type_ref),
                        )),
                        is_getter: *kind == As3MethodKind::Getter,
                        is_setter: *kind == As3MethodKind::Setter,
                    });
                }
                Stmt::As3InlineBody(body) => {
                    lowered.push(ast::InterfaceMember::Init(self.method_stmts(body)));
                }
                _ => lowered.push(ast::InterfaceMember::Init(vec![self.stmt(member)])),
            }
        }
        ast::Stmt::new(ast::StmtKind::Interface(
            ast::InterfaceDef::new(Symbol::intern(name), lowered)
                .with_attrs(attrs_of(modifiers))
                .with_metadata(metadata_of(metadata))
                .with_bases(supers.iter().map(|s| names::type_ref(s)).collect()),
        ))
    }

    /// Method/getter/setter/function declaration.
    #[must_use]
    pub(super) fn method_stmt(&self, args: &MethodStmtInputs) -> ast::Stmt {
        let MethodStmtInputs {
            modifiers,
            name,
            kind,
            parameters,
            return_type,
            body,
            metadata,
        } = *args;
        let sig = ast::FunctionSig::new(params_of(parameters), return_type.map(names::type_ref));
        let name = (!name.is_empty()).then(|| Symbol::intern(name));
        let mut def = match (kind, name) {
            (As3MethodKind::Getter, Some(name)) => ast::FunctionDef::new_getter(name, sig),
            (As3MethodKind::Setter, Some(name)) => ast::FunctionDef::new_setter(name, sig),
            (_, name) => ast::FunctionDef::new(name, sig),
        };
        def = def
            .with_attrs(attrs_of(modifiers))
            .with_metadata(metadata_of(metadata));
        if let Some(body) = body {
            def = def.with_statements(self.method_stmts(body));
        }
        ast::Stmt::new(ast::StmtKind::Function(def))
    }
}

/// One pragma argument text (`true`, `34`, `"s"`, identifier).
fn pragma_arg(arg: &str) -> Option<ast::PragmaArg> {
    let is_number = arg
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit() || c == '-' || c == '+')
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | 'x' | 'X'));
    if arg == "true" {
        Some(ast::PragmaArg::Bool(true))
    } else if arg == "false" {
        Some(ast::PragmaArg::Bool(false))
    } else if arg.starts_with('"') && arg.ends_with('"') && arg.len() >= 2 {
        Some(ast::PragmaArg::Str(
            decode_string_escapes(&arg[1..arg.len() - 1]).into_owned(),
        ))
    } else if is_number {
        Some(ast::PragmaArg::Number(arg.to_string()))
    } else if names::is_plain_segment(arg) {
        Some(ast::PragmaArg::Ident(Symbol::intern(arg)))
    } else {
        None
    }
}

/// `use` pragma text to structured items (`precision 34`,
/// `id arg`, comma lists), `None` when a shape is unfamiliar.
fn pragma_items(text: &str) -> Option<Vec<ast::PragmaItem>> {
    if text.trim().is_empty() {
        return None;
    }
    let mut items = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (name, arg) = match part.split_once(char::is_whitespace) {
            Some((name, arg)) => (name, Some(arg.trim())),
            None => (part, None),
        };
        if !names::is_plain_segment(name) {
            return None;
        }
        let arg = arg.map(pragma_arg);
        let arg = match arg {
            Some(arg) => Some(arg?),
            None => None,
        };
        items.push(ast::PragmaItem {
            name: Symbol::intern(name),
            arg,
        });
    }
    Some(items)
}
