//! Resolver: expression and function resolution.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2/resolver.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: moved verbatim except imports.

use super::{ModuleContext, resolve_statement_vec};
use crate::ast;
use crate::hir;
use crate::hir::scope::Scope;
use crate::resolver::special_functions::resolve_special_call;
use crate::span::{Span, Spanned};

fn resolve_expr_box(context: &mut ModuleContext, input: &ast::Expr) -> Box<hir::Expr> {
    Box::new(resolve_expr(context, input))
}

pub(super) fn resolve_expr_vec(context: &mut ModuleContext, input: &[ast::Expr]) -> Vec<hir::Expr> {
    input
        .iter()
        .map(|expr| resolve_expr(context, expr))
        .collect()
}

fn resolve_constant(constant: &ast::ConstantKind) -> hir::ConstantKind {
    match constant {
        ast::ConstantKind::String(v) => hir::ConstantKind::String(v.clone()),
        ast::ConstantKind::Identifier(v) => match v.as_str() {
            "true" => hir::ConstantKind::Boolean(true),
            "false" => hir::ConstantKind::Boolean(false),
            other => hir::ConstantKind::Identifier(other.to_owned()),
        },
        ast::ConstantKind::Float(v) => hir::ConstantKind::Float(v.value),
        ast::ConstantKind::Integer(v) => hir::ConstantKind::Integer(v.value),
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "exhaustive AST-to-HIR expr resolution kept in one match"
)]
pub(super) fn resolve_expr(context: &mut ModuleContext, input: &ast::Expr) -> hir::Expr {
    let span = input.span;
    let result = match &input.value {
        ast::ExprKind::Constant(ast::ConstantKind::Identifier(identifier)) => {
            if let Some(path) = context.expand_identifier((*identifier).clone(), input.span) {
                return path;
            }
            hir::ExprKind::Constant(resolve_constant(&ast::ConstantKind::Identifier(
                identifier.clone(),
            )))
        }
        ast::ExprKind::Constant(value) => hir::ExprKind::Constant(resolve_constant(value)),
        ast::ExprKind::Call { name, args } => resolve_call(context, span, name, args),
        ast::ExprKind::New { name, args } => {
            if let ast::ExprKind::Constant(ast::ConstantKind::Identifier(identifier)) = &name.value
            {
                context.add_dependency(span, identifier, false);
            }
            hir::ExprKind::New {
                name: resolve_expr_box(context, name),
                args: resolve_expr_vec(context, args),
            }
        }
        ast::ExprKind::BinaryOperator(op, left, right) => hir::ExprKind::BinaryOperator(
            *op,
            resolve_expr_box(context, left),
            resolve_expr_box(context, right),
        ),
        ast::ExprKind::UnaryOperator(op, value) => {
            hir::ExprKind::UnaryOperator(*op, resolve_expr_box(context, value))
        }
        ast::ExprKind::Parenthesis(expr) => return resolve_expr(context, expr),
        ast::ExprKind::PseudoCall { name, args } => {
            context.error(
                format!("Pseudo-call `{name}` cannot be compiled (printer-only form)."),
                span,
            );
            let _ = args;
            hir::ExprKind::Constant(hir::ConstantKind::Integer(0))
        }
        ast::ExprKind::RawText(_) => {
            context.error(
                "Raw text expressions cannot be compiled (printer-only form).",
                span,
            );
            hir::ExprKind::Constant(hir::ConstantKind::Integer(0))
        }
        ast::ExprKind::Placeholder(_) => {
            context.error(
                "Placeholder expressions cannot be compiled (printer-only form).",
                span,
            );
            hir::ExprKind::Constant(hir::ConstantKind::Integer(0))
        }
        ast::ExprKind::Ternary { condition, yes, no } => hir::ExprKind::Ternary {
            condition: resolve_expr_box(context, condition),
            yes: resolve_expr_box(context, yes),
            no: resolve_expr_box(context, no),
        },
        ast::ExprKind::InitObject(values) => hir::ExprKind::InitObject(
            values
                .iter()
                .map(|(name, value)| {
                    let key = match name {
                        ast::ObjectKey::Name(name) => name.clone(),
                        ast::ObjectKey::Computed(key_expr) => {
                            context.error(
                                "Parenthesized object keys cannot be compiled (printer-only form).",
                                key_expr.span,
                            );
                            let _ = resolve_expr(context, key_expr);
                            String::new()
                        }
                    };
                    (key, resolve_expr(context, value))
                })
                .collect(),
        ),
        ast::ExprKind::Comma(values) => {
            context.error(
                "Comma expressions cannot be compiled (printer-only form).",
                span,
            );
            for value in values {
                let _ = resolve_expr(context, value);
            }
            hir::ExprKind::Constant(hir::ConstantKind::Integer(0))
        }
        ast::ExprKind::Declare(decl) => {
            context.error(
                "Variable declarations in expression position cannot be compiled (printer-only form).",
                span,
            );
            if let Some(value) = &decl.value.value {
                let _ = resolve_expr(context, value);
            }
            hir::ExprKind::Constant(hir::ConstantKind::Integer(0))
        }
        ast::ExprKind::InitArray(values) => hir::ExprKind::InitArray(
            values
                .iter()
                .map(|expr| resolve_expr(context, expr))
                .collect(),
        ),
        ast::ExprKind::Field(object, field) => {
            // This looks weird and it will match on parts of the same expr multiple times (e.g. `(a.b).(c)` + `(a).(b)` both get checked)
            // But Flash works this way too. `foo.bar.baz.enabled = true` will try to load `foo.as`, `foo/bar.as`, `foo/bar/baz.as` and even `foo/bar/baz/enabled.as`
            // There's simply no way to know if such a reference is for a class on disk, without just assuming it'll work at runtime and possibly load something extra if we find it.
            // (Actually - there's one caveat here; Flash won't check if it knows there's a variable by the same name/prefix in scope, but at the time of writing this, Rascal doesn't have scope resolution)
            if let Some(path) = try_field_to_path(&object.value, &field.value) {
                context.add_dependency(span, &path, false);
            }

            hir::ExprKind::Field(
                resolve_expr_box(context, object),
                resolve_expr_box(context, field),
            )
        }
        ast::ExprKind::TypeOf(value) => hir::ExprKind::TypeOf(resolve_expr_box(context, value)),
        ast::ExprKind::Delete(value) => hir::ExprKind::Delete(resolve_expr_box(context, value)),
        ast::ExprKind::Void(value) => hir::ExprKind::Void(resolve_expr_box(context, value)),
        ast::ExprKind::Function(function) => {
            if function.signature.function_type != ast::FunctionType::Regular {
                context.error(
                    "Getter/setter declarations are not permitted here.",
                    input.span,
                );
            }
            hir::ExprKind::Function(Box::new(resolve_function(context, function, false)))
        }
        ast::ExprKind::GetVariable(name) => {
            hir::ExprKind::GetVariable(resolve_expr_box(context, name))
        }
        ast::ExprKind::SetVariable(name, value) => hir::ExprKind::SetVariable(
            resolve_expr_box(context, name),
            resolve_expr_box(context, value),
        ),
        ast::ExprKind::NullConditional { base, name } => hir::ExprKind::NullConditional {
            base: resolve_expr_box(context, base),
            name: resolve_expr_box(context, name),
        },
        ast::ExprKind::ApplyType { object, params } => hir::ExprKind::ApplyType {
            object: resolve_expr_box(context, object),
            params: params
                .iter()
                .map(|expr| resolve_expr(context, expr))
                .collect(),
        },
        ast::ExprKind::Descendants { object, name } => hir::ExprKind::Descendants {
            object: resolve_expr_box(context, object),
            name: resolve_expr_box(context, name),
        },
        ast::ExprKind::Filter { object, predicate } => hir::ExprKind::Filter {
            object: resolve_expr_box(context, object),
            predicate: resolve_expr_box(context, predicate),
        },
    };
    hir::Expr::new(input.span, result)
}

fn try_field_to_path(obj: &ast::ExprKind, key: &ast::ExprKind) -> Option<String> {
    let mut path = vec![];

    if let ast::ExprKind::Constant(ast::ConstantKind::String(identifier)) = key {
        path.push(identifier.as_str());
    } else {
        return None;
    }

    let mut parent = obj;
    loop {
        match parent {
            ast::ExprKind::Constant(ast::ConstantKind::Identifier(identifier)) => {
                path.push(identifier);
                break;
            }
            ast::ExprKind::Field(obj, key) => {
                parent = obj;
                if let ast::ExprKind::Constant(ast::ConstantKind::String(key)) = &key.value {
                    path.push(key.as_str());
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }

    Some(
        path.iter()
            .rev()
            .map(|s| (*s).to_owned())
            .collect::<Vec<_>>()
            .join("."),
    )
}

fn resolve_call(
    context: &mut ModuleContext,
    span: Span,
    name: &ast::Expr,
    args: &[ast::Expr],
) -> hir::ExprKind {
    if let ast::Expr {
        value: ast::ExprKind::Constant(ast::ConstantKind::Identifier(name)),
        ..
    } = name
        && let Some(special) = resolve_special_call(context, span, name.as_str(), args)
    {
        return special;
    }
    let name = resolve_expr_box(context, name);
    let mut args = resolve_expr_vec(context, args);
    // Casts are kinda indistinguishable from function calls in terms of syntax;
    // If we've loaded a class or interface with the given name, then that's a cast. Probably.
    if context.add_dependency_by_path(&name, false)
        && args.len() == 1
        && let Some(object) = args.pop()
    {
        return hir::ExprKind::CastToObject {
            class: name,
            object: Box::new(object),
        };
    }
    hir::ExprKind::Call { name, args }
}

pub(super) fn resolve_function(
    context: &mut ModuleContext,
    input: &ast::Function,
    is_static: bool,
) -> hir::Function {
    let mut body = resolve_statement_vec(context, &input.body);
    if let Some(name) = input.signature.name.clone()
        && input.signature.function_type == ast::FunctionType::Setter
    {
        // No idea why Flash does this, but every `set function foo(value)` gets a `return __get_foo();` at the end.
        let mut getter = Box::new(ast::Expr::new(
            name.span,
            ast::ExprKind::Constant(ast::ConstantKind::String(format!("__get__{}", name.value))),
        ));
        if !is_static {
            getter = Box::new(ast::Expr::new(
                name.span,
                ast::ExprKind::Field(
                    Box::new(ast::Expr::new(
                        name.span,
                        ast::ExprKind::Constant(ast::ConstantKind::Identifier("this".to_owned())),
                    )),
                    getter,
                ),
            ));
        }
        body.push(hir::StatementKind::Return(vec![resolve_expr(
            context,
            &ast::Expr::new(
                name.span,
                ast::ExprKind::Call {
                    name: getter,
                    args: vec![],
                },
            ),
        )]));
    }
    let args = input
        .signature
        .args
        .iter()
        .map(|arg| hir::FunctionArgument {
            name: arg.name.clone(),
            type_name: resolve_opt_type_name(context, arg.type_name.as_ref()),
            register: None,
        })
        .collect();
    let scope = Scope::for_function(
        &args,
        &mut body,
        context.class_name.clone(),
        context.super_name.clone(),
    );
    hir::Function {
        signature: hir::FunctionSignature {
            name: input
                .signature
                .name
                .as_ref()
                .map(|name| Spanned::new(name.span, name.value.clone())),
            args,
            return_type: resolve_opt_type_name(context, input.signature.return_type.as_ref()),
        },
        body,
        scope,
        ..Default::default()
    }
}

pub(super) fn resolve_type_name(
    context: &mut ModuleContext,
    type_name: &Spanned<String>,
) -> Spanned<String> {
    let expanded = context.expand_typename(&type_name.value);
    context.add_dependency(type_name.span, &expanded, true);
    Spanned::new(type_name.span, expanded)
}

pub(super) fn resolve_opt_type_name(
    context: &mut ModuleContext,
    type_name: Option<&Spanned<String>>,
) -> Option<Spanned<String>> {
    type_name.map(|type_name| resolve_type_name(context, type_name))
}
