//! Resolver: statement resolution.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2/resolver.rs (split)`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: moved verbatim except imports; added arms for `DoWhile`, `TimelineHandler` (lowered to `this.on<Event> = function(){…}`, unknown events are loud errors), `IntrinsicClass` (script-context error), and recovery `Error` (no-op).

use super::expr::{resolve_expr, resolve_expr_vec, resolve_opt_type_name, resolve_type_name};
use super::{ModuleContext, resolve_statement_vec};
use crate::ast;
use crate::hir;
use crate::hir::EnumeratorTarget;
use crate::lexer::Lexer;
use crate::parser;
use crate::resolver::error::ParsingError;
use crate::span::{Span, Spanned};

/// Loud rejection for printer-only statement forms.
fn printer_only_stmt(context: &mut ModuleContext, span: Span, message: &str) -> hir::StatementKind {
    context.error(message, span);
    hir::StatementKind::Block(vec![])
}

fn resolve_statement_box(
    context: &mut ModuleContext,
    input: &ast::Statement,
) -> Box<hir::StatementKind> {
    Box::new(resolve_statement(context, input))
}

pub(super) fn resolve_statement(
    context: &mut ModuleContext,
    input: &ast::Statement,
) -> hir::StatementKind {
    match &input.value {
        ast::StatementKind::Include(path) => resolve_include(context, input, path.as_str()),
        ast::StatementKind::Declare(declarations) => resolve_declare_stmt(context, declarations),
        ast::StatementKind::Return(values) => {
            hir::StatementKind::Return(resolve_expr_vec(context, values))
        }
        ast::StatementKind::Throw(values) => {
            hir::StatementKind::Throw(resolve_expr_vec(context, values))
        }
        ast::StatementKind::Expr(expr) => hir::StatementKind::Expr(resolve_expr(context, expr)),
        ast::StatementKind::Block(statements) => {
            hir::StatementKind::Block(resolve_statement_vec(context, statements))
        }
        ast::StatementKind::ForIn { condition, body } => hir::StatementKind::ForIn {
            condition: resolve_for_condition(context, condition),
            body: resolve_statement_box(context, body),
        },
        ast::StatementKind::While { condition, body } => hir::StatementKind::While {
            condition: resolve_expr(context, condition),
            body: resolve_statement_box(context, body),
        },
        ast::StatementKind::If { condition, yes, no } => hir::StatementKind::If {
            condition: resolve_expr(context, condition),
            yes: resolve_statement_box(context, yes),
            no: no
                .as_ref()
                .map(|statement| resolve_statement_box(context, statement)),
        },
        // HIR has no labeled break/continue yet: labels lower to
        // the plain innermost form (printer fidelity only).
        ast::StatementKind::Break(_) => hir::StatementKind::Break,
        ast::StatementKind::Continue(_) => hir::StatementKind::Continue,
        ast::StatementKind::Labeled { body, .. } => resolve_statement(context, body),
        ast::StatementKind::StrictMode => printer_only_stmt(
            context,
            input.span,
            "Strict mode directives cannot be compiled (printer-only form).",
        ),
        ast::StatementKind::RawText(_) => printer_only_stmt(
            context,
            input.span,
            "Raw text statements cannot be compiled (printer-only form).",
        ),
        ast::StatementKind::Try(try_catch) => resolve_try(context, try_catch),
        ast::StatementKind::WaitForFrame {
            frame,
            scene,
            if_loaded,
        } => hir::StatementKind::WaitForFrame {
            frame: resolve_expr(context, frame),
            scene: scene.as_ref().map(|expr| resolve_expr(context, expr)),
            if_loaded: resolve_statement_box(context, if_loaded),
        },
        ast::StatementKind::TellTarget { target, body } => hir::StatementKind::TellTarget {
            target: resolve_expr(context, target),
            body: resolve_statement_box(context, body),
        },
        ast::StatementKind::InlinePCode(pcode) => hir::StatementKind::InlinePCode((*pcode).clone()),
        ast::StatementKind::With { target, body } => hir::StatementKind::With {
            target: resolve_expr(context, target),
            body: resolve_statement_box(context, body),
        },
        ast::StatementKind::Switch { target, elements } => {
            resolve_switch(context, target, elements)
        }
        ast::StatementKind::Import(import) => {
            context.import(
                input.span,
                import.path.iter().map(|s| (*s).clone()).collect(),
                (*import.name).to_owned(),
            );
            hir::StatementKind::Block(vec![]) // todo, resolving statements shouldn't be a 1:1, we should be able to do nothing here
        }
        ast::StatementKind::DoWhile { condition, body } => hir::StatementKind::DoWhile {
            condition: resolve_expr(context, condition),
            body: resolve_statement_box(context, body),
        },
        ast::StatementKind::TimelineHandler {
            clip_event,
            event,
            body,
        } => resolve_timeline_handler(context, input.span, *clip_event, event, body),
        ast::StatementKind::Error => hir::StatementKind::Block(vec![]),
        ast::StatementKind::Interface { .. }
        | ast::StatementKind::Class { .. }
        | ast::StatementKind::IntrinsicClass { .. } => {
            if context.is_script {
                context.error(
                    "Classes may only be defined in external ActionScript 2.0 class scripts.",
                    input.span,
                );
                hir::StatementKind::Block(vec![]) // todo, resolving statements shouldn't be a 1:1, we should be able to do nothing here
            } else {
                context.error(
                    "Class and interface definitions cannot be nested.",
                    input.span,
                );
                hir::StatementKind::Block(vec![]) // todo, resolving statements shouldn't be a 1:1, we should be able to do nothing here
            }
        }
    }
}

fn resolve_for_condition(
    context: &mut ModuleContext,
    input: &ast::ForCondition,
) -> hir::ForCondition {
    match input {
        ast::ForCondition::Enumerate {
            variable,
            declare,
            object,
        } => hir::ForCondition::Enumerate {
            target: EnumeratorTarget::Variable {
                name: (*variable).clone(),
                declare: *declare,
            },
            object: resolve_expr(context, object),
        },
        ast::ForCondition::Classic {
            initialize,
            condition,
            update,
        } => hir::ForCondition::Classic {
            initialize: initialize
                .as_ref()
                .map(|statement| resolve_statement_box(context, statement)),
            condition: resolve_expr_vec(context, condition),
            update: resolve_expr_vec(context, update),
        },
    }
}

fn resolve_declaration(context: &mut ModuleContext, input: &ast::Declaration) -> hir::Declaration {
    hir::Declaration {
        name: Spanned::new(input.name.span, input.name.value.clone()),
        type_name: resolve_opt_type_name(context, input.type_name.as_ref()),
        value: input.value.as_ref().map(|expr| resolve_expr(context, expr)),
    }
}

fn resolve_catch(context: &mut ModuleContext, input: &ast::Catch) -> hir::Catch {
    hir::Catch {
        name: Spanned::new(input.name.span, input.name.value.clone()),
        body: resolve_statement_vec(context, &input.body),
    }
}

fn resolve_switch_element(
    context: &mut ModuleContext,
    input: &ast::SwitchElement,
) -> hir::SwitchElement {
    match input {
        ast::SwitchElement::Case(expr) => hir::SwitchElement::Case(resolve_expr(context, expr)),
        ast::SwitchElement::Default => hir::SwitchElement::Default,
        ast::SwitchElement::Statement(statement) => {
            hir::SwitchElement::Statement(resolve_statement(context, statement))
        }
    }
}

/// Map a timeline-handler event to its `this.on<Event>`
/// property name. Clip events and button events use
/// disjoint tables; an unknown event for the handler kind is a
/// loud resolver error, never a silent pass-through.
fn timeline_handler_name(clip_event: bool, event: &str) -> Option<&'static str> {
    Some(match (clip_event, event) {
        (true, "enterFrame") => "onEnterFrame",
        (true, "exitFrame") => "onExitFrame",
        (true, "load") => "onLoad",
        (true, "unload") => "onUnload",
        (true, "mouseDown") => "onMouseDown",
        (true, "mouseUp") => "onMouseUp",
        (true, "keyDown") => "onKeyDown",
        (true, "keyUp") => "onKeyUp",
        (true, "data") => "onData",
        (false, "press") => "onPress",
        (false, "release") => "onRelease",
        (false, "releaseOutside") => "onReleaseOutside",
        (false, "rollOver") => "onRollOver",
        (false, "rollOut") => "onRollOut",
        (false, "dragOver") => "onDragOver",
        (false, "dragOut") => "onDragOut",
        (false, "keyPress") => "onKeyPress",
        _ => return None,
    })
}

/// Lower `on(event) stmt` / `onClipEvent(event) stmt` to the
/// synthetic assignment `this.<handler> = function() { stmt }`
/// resolved through the normal expression path (
/// upstream miscompiled these as call+block — design §7).
fn resolve_timeline_handler(
    context: &mut ModuleContext,
    span: Span,
    clip_event: bool,
    event: &Spanned<String>,
    body: &ast::Statement,
) -> hir::StatementKind {
    let Some(handler) = timeline_handler_name(clip_event, &event.value) else {
        context.error(
            format!("Unknown timeline handler event `{}`.", event.value),
            span,
        );
        return hir::StatementKind::Block(vec![]);
    };
    let function = ast::Expr::new(
        span,
        ast::ExprKind::Function(ast::Function {
            signature: ast::FunctionSignature {
                name: None,
                args: vec![],
                return_type: None,
                function_type: ast::FunctionType::Regular,
            },
            body: vec![body.clone()],
        }),
    );
    let this_expr = ast::Expr::new(
        span,
        ast::ExprKind::Constant(ast::ConstantKind::Identifier("this".to_owned())),
    );
    let field = ast::Expr::new(
        span,
        ast::ExprKind::Field(
            Box::new(this_expr),
            Box::new(ast::Expr::new(
                span,
                ast::ExprKind::Constant(ast::ConstantKind::String(handler.to_owned())),
            )),
        ),
    );
    let assign = ast::Expr::new(
        span,
        ast::ExprKind::BinaryOperator(
            ast::BinaryOperator::Assign,
            Box::new(field),
            Box::new(function),
        ),
    );
    hir::StatementKind::Expr(resolve_expr(context, &assign))
}

/// `#include` resolution extracted from `resolve_statement`
/// (layout split; body unchanged).
fn resolve_include(
    context: &mut ModuleContext,
    input: &ast::Statement,
    path: &str,
) -> hir::StatementKind {
    let source_file = match context
        .source_set
        .get_or_load(path.to_string(), context.provider)
    {
        Ok(source_file) => source_file,
        Err(e) => {
            context.errors.push(ParsingError::new(
                format!("Could not load file '{path}': {e}"),
                input.span,
            ));
            return hir::StatementKind::Block(vec![]);
        }
    };
    let tokens = Lexer::new(&source_file.source, source_file.file_id).into_vec();
    let ast = match parser::parse_tokens(
        &source_file.source,
        &tokens,
        source_file.file_id,
        Some(path.to_string()),
    ) {
        Ok(ast) => ast,
        Err(diags) => {
            for diag in diags {
                context.errors.push(diag.into());
            }
            return hir::StatementKind::Block(vec![]);
        }
    };
    hir::StatementKind::Block(resolve_statement_vec(context, &ast.statements))
}

/// `try` resolution extracted from `resolve_statement`
/// (layout split; body unchanged).
fn resolve_try(context: &mut ModuleContext, try_catch: &ast::TryCatch) -> hir::StatementKind {
    hir::StatementKind::Try(hir::TryCatch {
        try_body: resolve_statement_vec(context, &try_catch.try_body),
        catch_all: try_catch
            .catch_all
            .as_ref()
            .map(|catch| resolve_catch(context, catch)),
        typed_catches: try_catch
            .typed_catches
            .iter()
            .map(|(type_name, catch)| {
                (
                    resolve_type_name(context, type_name),
                    resolve_catch(context, catch),
                )
            })
            .collect(),
        finally: resolve_statement_vec(context, &try_catch.finally),
    })
}

/// `switch` resolution extracted from `resolve_statement`
/// (layout split; body unchanged).
fn resolve_switch(
    context: &mut ModuleContext,
    target: &ast::Expr,
    elements: &[ast::SwitchElement],
) -> hir::StatementKind {
    hir::StatementKind::Switch {
        target: resolve_expr(context, target),
        elements: elements
            .iter()
            .map(|element| resolve_switch_element(context, element))
            .collect(),
    }
}

/// `var` declaration resolution extracted from
/// `resolve_statement` (layout split; body unchanged).
fn resolve_declare_stmt(
    context: &mut ModuleContext,
    declarations: &[Spanned<ast::Declaration>],
) -> hir::StatementKind {
    if let Some(declaration) = declarations.first()
        && declarations.len() == 1
    {
        hir::StatementKind::Declare(Box::new(resolve_declaration(context, declaration)))
    } else {
        hir::StatementKind::Block(
            declarations
                .iter()
                .map(|d| hir::StatementKind::Declare(Box::new(resolve_declaration(context, d))))
                .collect(),
        )
    }
}
