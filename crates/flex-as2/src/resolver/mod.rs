//! Resolver: AST → HIR lowering (module context, entry point, class/interface dispatch).
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2/resolver.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): crate-local imports; split into class/stmt/expr submodules; `type_path_to_file_path` home; FLEX-324 gap arms (intrinsic/timeline/do-while) in the submodules' match arms.

pub(crate) mod class;
pub(crate) mod error;
pub(crate) mod expr;
mod special_functions;
mod special_properties;
pub(crate) mod stmt;

use crate::ast;
use crate::global_types::GLOBAL_TYPES;
use crate::hir;
use crate::hir::scope::Scope;
use crate::provider::SourceProvider;
use crate::resolver::class::{resolve_class, resolve_interface, resolve_intrinsic_class};
use crate::resolver::error::ParsingError;
use crate::resolver::stmt::resolve_statement;
use crate::sources::SourceSet;
use crate::span::{Span, Spanned};
use indexmap::IndexSet;
use std::collections::HashMap;

struct ModuleContext<'a> {
    imports: HashMap<String, Vec<String>>,
    errors: Vec<ParsingError>,
    dependencies: IndexSet<String>,
    provider: &'a dyn SourceProvider,
    source_set: &'a mut SourceSet,
    known_script_paths: &'a IndexSet<String>,
    is_script: bool,
    class_name: Option<Spanned<String>>,
    super_name: Option<Spanned<String>>,
    class_members: HashMap<String, bool>,
}

impl<'a> ModuleContext<'a> {
    fn new(
        provider: &'a dyn SourceProvider,
        source_set: &'a mut SourceSet,
        is_script: bool,
        class_name: Option<Spanned<String>>,
        known_script_paths: &'a IndexSet<String>,
    ) -> Self {
        Self {
            imports: HashMap::new(),
            errors: vec![],
            dependencies: IndexSet::new(),
            provider,
            source_set,
            is_script,
            class_name,
            super_name: None,
            class_members: HashMap::new(),
            known_script_paths,
        }
    }

    fn set_super_name(&mut self, name: Option<Spanned<String>>) {
        self.super_name = name;
    }

    fn import(&mut self, span: Span, path: Vec<String>, name: String) {
        if path.is_empty() {
            self.add_dependency(span, &name, true);
        } else {
            self.add_dependency(span, &format!("{}.{}", path.join("."), name), true);
        }
        self.imports.insert(name, path);
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "upstream error() takes impl ToString by value"
    )]
    fn error(&mut self, message: impl ToString, span: Span) {
        self.errors
            .push(ParsingError::new(message.to_string(), span));
    }

    fn expand_identifier(&self, name: String, span: Span) -> Option<hir::Expr> {
        if let Some(is_static) = self.class_members.get(&name)
            && let Some(class_name) = &self.class_name
        {
            let parent = if *is_static {
                Box::new(hir::Expr::new(
                    span,
                    hir::ExprKind::Constant(hir::ConstantKind::Identifier(
                        class_name.value.clone(),
                    )),
                ))
            } else {
                Box::new(hir::Expr::new(
                    span,
                    hir::ExprKind::Constant(hir::ConstantKind::Identifier("this".to_owned())),
                ))
            };
            return Some(hir::Expr::new(
                span,
                hir::ExprKind::Field(
                    parent,
                    Box::new(hir::Expr::new(
                        span,
                        hir::ExprKind::Constant(hir::ConstantKind::String(name)),
                    )),
                ),
            ));
        }
        if let Some(path) = self.imports.get(&name)
            && !path.is_empty()
        {
            let mut parent = Box::new(hir::Expr::new(
                span,
                hir::ExprKind::Constant(hir::ConstantKind::Identifier(
                    path.first().cloned().unwrap_or_default(),
                )),
            ));
            let wrap_parent = |parent: Box<hir::Expr>, child: String| {
                hir::Expr::new(
                    span,
                    hir::ExprKind::Field(
                        parent,
                        Box::new(hir::Expr::new(
                            span,
                            hir::ExprKind::Constant(hir::ConstantKind::String(child)),
                        )),
                    ),
                )
            };
            for segment in path.iter().skip(1) {
                parent = Box::new(wrap_parent(parent, segment.to_owned()));
            }
            return Some(wrap_parent(parent, name));
        }
        None
    }

    fn expand_typename(&self, name: &str) -> String {
        if let Some(path) = self.imports.get(name) {
            if path.is_empty() {
                name.to_string()
            } else {
                format!("{}.{name}", path.join("."))
            }
        } else {
            name.to_owned()
        }
    }

    fn add_dependency(&mut self, span: Span, name: &str, required: bool) -> bool {
        if GLOBAL_TYPES.contains(&name) {
            return true;
        }
        let path = type_path_to_file_path(name);
        if self.known_script_paths.contains(&path) || !self.provider.is_file(&path) {
            if required {
                self.error(
                    format!("The class or interface `{name}` could not be loaded."),
                    span,
                );
            }
            return false;
        }
        self.dependencies.insert(name.to_owned());
        true
    }

    fn add_dependency_by_path(&mut self, expr: &hir::Expr, required: bool) -> bool {
        if let Ok(path) = identifiers_to_path(expr) {
            self.add_dependency(expr.span, &path.join("."), required)
        } else {
            false
        }
    }

    fn add_class_member(&mut self, name: &str, is_static: bool) {
        self.class_members.insert(name.to_owned(), is_static);
    }
}

/// Turns `foo.bar.baz` (Field{parent=Field{parent=foo, child={bar}}, child=baz}) into `"foo.bar.baz"`
pub fn identifiers_to_path(mut expr: &hir::ExprKind) -> Result<Vec<&str>, ()> {
    let mut path = vec![];

    loop {
        match expr {
            hir::ExprKind::Constant(hir::ConstantKind::Identifier(identifier)) => {
                path.push(identifier.as_str());
                break;
            }
            hir::ExprKind::Field(parent, child) => {
                match &child.value {
                    hir::ExprKind::Constant(hir::ConstantKind::String(identifier)) => {
                        path.push(identifier.as_str());
                    }
                    _ => return Err(()),
                }

                expr = &parent.value;
            }
            _ => return Err(()),
        }
    }

    path.reverse();
    Ok(path)
}

pub fn resolve_hir<P: SourceProvider>(
    provider: &P,
    source_set: &mut SourceSet,
    ast: &ast::Document,
    is_script: bool,
    expected_name: &str,
    known_script_paths: &IndexSet<String>,
) -> (hir::Document, Vec<ParsingError>, IndexSet<String>) {
    let mut context = ModuleContext::new(
        provider,
        source_set,
        is_script,
        if expected_name.is_empty() {
            None
        } else {
            Some(Spanned::new(Span::default(), expected_name.to_owned()))
        },
        known_script_paths,
    );
    let document = if is_script {
        let mut statements = resolve_statement_vec(&mut context, &ast.statements);
        let scope = Scope::for_root(&mut statements);
        hir::Document::Script { statements, scope }
    } else {
        resolve_class_or_interface(&mut context, &ast.statements, expected_name)
    };
    (document, context.errors, context.dependencies)
}

fn resolve_statement_vec(
    context: &mut ModuleContext,
    input: &[ast::Statement],
) -> Vec<hir::StatementKind> {
    input
        .iter()
        .map(|statement| resolve_statement(context, statement))
        .collect()
}

fn resolve_class_or_interface(
    context: &mut ModuleContext,
    input: &[ast::Statement],
    expected_name: &str,
) -> hir::Document {
    let mut result = None;
    for statement in input {
        match &statement.value {
            ast::StatementKind::Import(import) => {
                context.import(
                    statement.span,
                    import.path.iter().map(|s| (*s).to_owned()).collect(),
                    (*import.name).to_owned(),
                );
            }
            ast::StatementKind::Interface {
                name,
                extends,
                body,
            } => {
                context.set_super_name(extends.clone());
                if name.value == expected_name {
                    if result.is_some() {
                        context.error(
                            "Only one class or interface can be defined per ActionScript 2.0 .as file.",
                            statement.span,
                        );
                        continue;
                    }
                    result = Some(hir::Document::Interface(resolve_interface(
                        context,
                        name.value.clone(),
                        extends.as_ref(),
                        body,
                    )));
                } else {
                    context.error(
                        format!("The class '{0}' needs to be defined in a file whose relative path is '{0}.as'.", name.value), name.span
                    );
                }
            }
            ast::StatementKind::IntrinsicClass {
                name,
                extends,
                members,
                ..
            } => {
                context.set_super_name(extends.clone());
                if name.value == expected_name {
                    if result.is_some() {
                        context.error(
                            "Only one class or interface can be defined per ActionScript 2.0 .as file.",
                            statement.span,
                        );
                        continue;
                    }
                    result = Some(hir::Document::Interface(resolve_intrinsic_class(
                        context,
                        name.value.clone(),
                        extends.as_ref(),
                        members,
                    )));
                } else {
                    context.error(
                        format!("The class '{0}' needs to be defined in a file whose relative path is '{0}.as'.", name.value), name.span
                    );
                }
            }
            ast::StatementKind::Class {
                name,
                extends,
                implements,
                members,
            } => {
                context.set_super_name(extends.clone());
                if name.value == expected_name {
                    if result.is_some() {
                        context.error(
                            "Only one class or interface can be defined per ActionScript 2.0 .as file.",
                            statement.span,
                        );
                        continue;
                    }
                    result = Some(hir::Document::Class(Box::new(resolve_class(
                        context,
                        Spanned::new(name.span, name.value.clone()),
                        extends.as_ref(),
                        implements,
                        members,
                    ))));
                } else {
                    context.error(
                        format!("The class '{0}' needs to be defined in a file whose relative path is '{0}.as'.", name.value), name.span
                    );
                }
            }
            _ => context.error(
                "ActionScript 2.0 class scripts may only define class or interface constructs.",
                statement.span,
            ),
        }
    }

    result.unwrap_or(hir::Document::Invalid)
}

/// Dotted type name → source file path (upstream
/// `internal/as2.rs::type_path_to_file_path`).
pub(crate) fn type_path_to_file_path(input: &str) -> String {
    format!("{}.as", input.replace('.', "/"))
}
