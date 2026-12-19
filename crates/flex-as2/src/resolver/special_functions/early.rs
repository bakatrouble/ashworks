//! Resolver: early legacy special-function handlers (first
//! part; see `mod.rs` for the dispatch).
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

pub(super) fn fn_chr(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::AsciiToChar(Box::new(value)))
    } else {
        context.error("Wrong number of parameters; chr requires exactly 1.", span);
        None
    }
}

pub(super) fn fn_call_frame(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let frame = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::CallFrame(Box::new(frame)))
    } else {
        context.error("Wrong number of parameters; call requires exactly 1.", span);
        None
    }
}

pub(super) fn fn_eval(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let name = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::GetVariable(Box::new(name)))
    } else {
        context.error("Wrong number of parameters; eval requires exactly 1.", span);
        None
    }
}

pub(super) fn fn_duplicate_movie_clip(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 3 {
        let source = resolve_expr(context, &args[0]);
        let target = resolve_expr(context, &args[1]);
        let depth = resolve_expr(context, &args[2]);
        Some(hir::ExprKind::DuplicateMovieClip {
            source: Box::new(source),
            target: Box::new(target),
            depth: Box::new(depth),
        })
    } else {
        context.error(
            "Wrong number of parameters; duplicateMovieClip requires exactly 3.",
            span,
        );
        None
    }
}

pub(super) fn fn_mbchr(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let name = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::MBAsciiToChar(Box::new(name)))
    } else {
        context.error(
            "Wrong number of parameters; mbchr requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_get_timer(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::GetTime)
    } else {
        context.error(
            "Wrong number of parameters; getTimer requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_get_version(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::GetVariable(Box::new(hir::Expr::new(
            span,
            hir::ExprKind::Constant(hir::ConstantKind::String("/:$version".to_string())),
        ))))
    } else {
        context.error(
            "Wrong number of parameters; getVersion requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_goto_and_play(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    let frame = if args.len() == 1 {
        // gotoAndPlay(frame)
        &args[0]
    } else if args.len() == 2 {
        // gotoAndPlay(scene, frame)
        // Scenes aren't a concept in a standalone compiler though, so the correct behaviour is to validate and then ignore the scene parameter
        // (That's what Flash does if it's a scene it doesn't recognise)
        if !matches!(
            args[0].value,
            ast::ExprKind::Constant(ast::ConstantKind::String(_))
        ) {
            context.error("Scene name must be quoted string.", args[0].span);
            return None;
        }
        &args[1]
    } else {
        context.error(
            "Wrong number of parameters; gotoAndPlay requires between 1 and 2.",
            span,
        );
        return None;
    };

    Some(hir::ExprKind::GotoFrame(
        Box::new(resolve_expr(context, frame)),
        true,
    ))
}

pub(super) fn fn_goto_and_stop(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    let frame = if args.len() == 1 {
        // gotoAndStop(frame)
        &args[0]
    } else if args.len() == 2 {
        // gotoAndStop(scene, frame)
        // Scenes aren't a concept in a standalone compiler though, so the correct behaviour is to validate and then ignore the scene parameter
        // (That's what Flash does if it's a scene it doesn't recognise)
        if !matches!(
            args[0].value,
            ast::ExprKind::Constant(ast::ConstantKind::String(_))
        ) {
            context.error("Scene name must be quoted string.", args[0].span);
            return None;
        }
        &args[1]
    } else {
        context.error(
            "Wrong number of parameters; gotoAndStop requires between 1 and 2.",
            span,
        );
        return None;
    };

    Some(hir::ExprKind::GotoFrame(
        Box::new(resolve_expr(context, frame)),
        false,
    ))
}

pub(super) fn fn_get_url(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    let (url, target, method) = if args.len() == 1 {
        let url = resolve_expr(context, &args[0]);
        (
            url,
            hir::Expr::new(
                span,
                hir::ExprKind::Constant(hir::ConstantKind::String(String::new())),
            ),
            hir::GetUrlMethod::None,
        )
    } else if args.len() == 2 {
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
            "Wrong number of parameters; getURL requires between 1 and 3.",
            span,
        );
        return None;
    };
    Some(hir::ExprKind::GetUrl {
        target: Box::new(target),
        url: Box::new(url),
        load_variables: false,
        load_target: false,
        method,
    })
}

pub(super) fn fn_load_movie(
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
            "Wrong number of parameters; loadMovie requires between 2 and 3.",
            span,
        );
        return None;
    };
    Some(hir::ExprKind::GetUrl {
        target: Box::new(target),
        url: Box::new(url),
        load_variables: false,
        load_target: true,
        method,
    })
}

pub(super) fn fn_load_movie_num(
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
            "Wrong number of parameters; loadMovieNum requires between 2 and 3.",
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
        load_variables: false,
        load_target: false,
        method,
    })
}

pub(super) fn fn_load_variables(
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
            "Wrong number of parameters; loadVariables requires between 2 and 3.",
            span,
        );
        return None;
    };
    Some(hir::ExprKind::GetUrl {
        target: Box::new(target),
        url: Box::new(url),
        load_variables: true,
        load_target: true,
        method,
    })
}
