//! Resolver: remaining legacy special-function handlers
//! (second half; see `mod.rs` for the dispatch).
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

use super::get_bounds_type;
use crate::resolver::ModuleContext;
use crate::resolver::expr::resolve_expr;
use crate::span::Span;
use crate::{ast, hir};

pub(super) fn fn_next_frame(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::NextFrame)
    } else {
        context.error(
            "Wrong number of parameters; nextFrame requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_prev_frame(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::PreviousFrame)
    } else {
        context.error(
            "Wrong number of parameters; prevFrame requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_prev_scene(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        // Scenes don't exist in a standalone compiler, and Flash's behaviour is to skip to frame 0 in this case
        Some(hir::ExprKind::GotoFrame(
            Box::new(hir::Expr::new(
                span,
                hir::ExprKind::Constant(hir::ConstantKind::Integer(0)),
            )),
            false,
        ))
    } else {
        context.error(
            "Wrong number of parameters; prevScene requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_next_scene(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        // Scenes don't exist in a standalone compiler, and Flash's behaviour is to skip to frame 0 in this case
        Some(hir::ExprKind::GotoFrame(
            Box::new(hir::Expr::new(
                span,
                hir::ExprKind::Constant(hir::ConstantKind::Integer(0)),
            )),
            false,
        ))
    } else {
        context.error(
            "Wrong number of parameters; nextScene requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_number(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::CastToNumber(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; number requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_ord(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::CharToAscii(Box::new(value)))
    } else {
        context.error("Wrong number of parameters; ord requires exactly 1.", span);
        None
    }
}

pub(super) fn fn_play(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::Play)
    } else {
        context.error("Wrong number of parameters; play requires exactly 0.", span);
        None
    }
}

pub(super) fn fn_fscommand(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    let (command, args) = if args.len() == 1 {
        let command = resolve_expr(context, &args[0]);
        (
            command,
            hir::Expr::new(
                span,
                hir::ExprKind::Constant(hir::ConstantKind::String(String::new())),
            ),
        )
    } else if args.len() == 2 {
        let command = resolve_expr(context, &args[0]);
        let args = resolve_expr(context, &args[1]);
        (command, args)
    } else {
        context.error(
            "Wrong number of parameters; FSCommand requires between 1 and 2.",
            span,
        );
        return None;
    };
    Some(hir::ExprKind::GetUrl {
        target: Box::new(args),
        url: Box::new(hir::Expr::new(
            span,
            hir::ExprKind::BinaryOperator(
                hir::BinaryOperator::StringAdd,
                Box::new(hir::Expr::new(
                    span,
                    hir::ExprKind::Constant(hir::ConstantKind::String("FSCommand:".to_string())),
                )),
                Box::new(command),
            ),
        )),
        load_variables: false,
        load_target: false,
        method: hir::GetUrlMethod::None,
    })
}

pub(super) fn fn_print(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 2 {
        let target = resolve_expr(context, &args[0]);
        let bounds = get_bounds_type(context, &args[1])?;
        let url = format!("print:{bounds}");

        Some(hir::ExprKind::GetUrl {
            target: Box::new(target),
            url: Box::new(hir::Expr::new(
                args[1].span,
                hir::ExprKind::Constant(hir::ConstantKind::String(url)),
            )),
            load_variables: false,
            load_target: false,
            method: hir::GetUrlMethod::None,
        })
    } else {
        context.error(
            "Wrong number of parameters; print requires exactly 2.",
            span,
        );
        None
    }
}

pub(super) fn fn_print_as_bitmap(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 2 {
        let target = resolve_expr(context, &args[0]);
        let bounds = get_bounds_type(context, &args[1])?;
        let url = format!("printasbitmap:{bounds}");

        Some(hir::ExprKind::GetUrl {
            target: Box::new(target),
            url: Box::new(hir::Expr::new(
                args[1].span,
                hir::ExprKind::Constant(hir::ConstantKind::String(url)),
            )),
            load_variables: false,
            load_target: false,
            method: hir::GetUrlMethod::None,
        })
    } else {
        context.error(
            "Wrong number of parameters; printAsBitmap requires exactly 2.",
            span,
        );
        None
    }
}

pub(super) fn fn_print_as_bitmap_num(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 2 {
        let target = resolve_expr(context, &args[0]);
        let bounds = get_bounds_type(context, &args[1])?;
        let url = format!("printasbitmap:{bounds}");

        Some(hir::ExprKind::GetUrl {
            target: Box::new(hir::Expr::new(
                span,
                hir::ExprKind::BinaryOperator(
                    hir::BinaryOperator::StringAdd,
                    Box::new(hir::Expr::new(
                        span,
                        hir::ExprKind::Constant(hir::ConstantKind::String("_level:".to_string())),
                    )),
                    Box::new(target),
                ),
            )),
            url: Box::new(hir::Expr::new(
                args[1].span,
                hir::ExprKind::Constant(hir::ConstantKind::String(url)),
            )),
            load_variables: false,
            load_target: false,
            method: hir::GetUrlMethod::None,
        })
    } else {
        context.error(
            "Wrong number of parameters; printAsBitmapNum requires exactly 2.",
            span,
        );
        None
    }
}

pub(super) fn fn_print_num(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 2 {
        let target = resolve_expr(context, &args[0]);
        let bounds = get_bounds_type(context, &args[1])?;
        let url = format!("print:{bounds}");

        Some(hir::ExprKind::GetUrl {
            target: Box::new(hir::Expr::new(
                span,
                hir::ExprKind::BinaryOperator(
                    hir::BinaryOperator::StringAdd,
                    Box::new(hir::Expr::new(
                        span,
                        hir::ExprKind::Constant(hir::ConstantKind::String("_level:".to_string())),
                    )),
                    Box::new(target),
                ),
            )),
            url: Box::new(hir::Expr::new(
                args[1].span,
                hir::ExprKind::Constant(hir::ConstantKind::String(url)),
            )),
            load_variables: false,
            load_target: false,
            method: hir::GetUrlMethod::None,
        })
    } else {
        context.error(
            "Wrong number of parameters; printNum requires exactly 2.",
            span,
        );
        None
    }
}
