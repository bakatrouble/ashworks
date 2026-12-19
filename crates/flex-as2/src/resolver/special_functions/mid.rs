//! Resolver: middle legacy special-function handlers (see
//! `mod.rs` for the dispatch).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/resolver/special_functions.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): split from
//! `special_functions.rs` for the 400-line layout gate; bodies
//! unchanged.

use super::get_method;
use crate::resolver::ModuleContext;
use crate::resolver::expr::resolve_expr;
use crate::span::Span;
use crate::{ast, hir};

pub(super) fn fn_load_variables_num(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    let (url, target, method) = if args.len() == 2 {
        let url = resolve_expr(context, &args[0]);
        let target = resolve_expr(context, &args[1]);
        (url, target, hir::GetUrlMethod::None)
    } else if args.len() == 3 {
        let url = resolve_expr(context, &args[0]);
        let target = resolve_expr(context, &args[1]);
        let method = get_method(context, &args[2])?;
        (url, target, method)
    } else {
        context.error(
            "Wrong number of parameters; loadVariablesNum requires between 2 and 3.",
            span,
        );
        return None;
    };
    Some(hir::ExprKind::GetUrl {
        target: Box::new(hir::Expr::new(
            span,
            hir::ExprKind::BinaryOperator(
                hir::BinaryOperator::StringAdd,
                Box::new(hir::Expr::new(
                    span,
                    hir::ExprKind::Constant(hir::ConstantKind::String("_level".to_string())),
                )),
                Box::new(target),
            ),
        )),
        url: Box::new(url),
        load_variables: true,
        load_target: false,
        method,
    })
}

pub(super) fn fn_int(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::CastToInteger(Box::new(value)))
    } else {
        context.error("Wrong number of parameters; int requires exactly 1.", span);
        None
    }
}

pub(super) fn fn_length(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::StringLength(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; length requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_mblength(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::MBStringLength(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; mblength requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_mbord(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::MBCharToAscii(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; mbord requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_mbsubstring(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() < 2 || args.len() > 3 {
        context.error(
            "Wrong number of parameters; mbsubstring requires between 2 and 3.",
            span,
        );
        return None;
    }
    let string = resolve_expr(context, &args[0]);
    let start = resolve_expr(context, &args[0]);
    let length = if let Some(length) = args.get(2) {
        resolve_expr(context, length)
    } else {
        hir::Expr::new(
            span,
            hir::ExprKind::Constant(hir::ConstantKind::Integer(-1)),
        )
    };
    Some(hir::ExprKind::MBSubstring {
        string: Box::new(string),
        start: Box::new(start),
        length: Box::new(length),
    })
}

pub(super) fn fn_substring(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() < 2 || args.len() > 3 {
        context.error(
            "Wrong number of parameters; substring requires between 2 and 3.",
            span,
        );
        return None;
    }
    let string = resolve_expr(context, &args[0]);
    let start = resolve_expr(context, &args[0]);
    let length = if let Some(length) = args.get(2) {
        resolve_expr(context, length)
    } else {
        hir::Expr::new(
            span,
            hir::ExprKind::Constant(hir::ConstantKind::Integer(-1)),
        )
    };
    Some(hir::ExprKind::Substring {
        string: Box::new(string),
        start: Box::new(start),
        length: Box::new(length),
    })
}
