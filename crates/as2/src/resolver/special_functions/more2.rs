//! Resolver: remaining legacy special-function handlers
//! (third part; see `mod.rs` for the dispatch).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/resolver/special_functions.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: split from
//! `special_functions.rs` for the 400-line layout gate; bodies
//! unchanged.

use crate::resolver::ModuleContext;
use crate::resolver::expr::resolve_expr;
use crate::resolver::special_properties::get_special_property;
use crate::span::Span;
use crate::{ast, hir};

pub(super) fn fn_start_drag(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() || args.len() > 6 {
        context.error(
            "Wrong number of parameters; startDrag requires between 1 and 6.",
            span,
        );
        return None;
    }
    let target = resolve_expr(context, &args[0]); // Only guaranteed argument
    let lock = match args.get(1) {
        Some(ast::Expr {
            value: ast::ExprKind::Constant(ast::ConstantKind::Identifier(value)),
            ..
        }) if value.as_str() == "true" => true,
        Some(ast::Expr {
            value: ast::ExprKind::Constant(ast::ConstantKind::Identifier(value)),
            ..
        }) if value.as_str() == "false" => false,
        None => false,
        Some(other) => {
            context.error("Lock center parameter must be true or false", other.span);
            return None;
        }
    };

    if args.len() == 6 {
        Some(hir::ExprKind::StartDrag {
            target: Box::new(target),
            lock,
            constraints: Some((
                Box::new(resolve_expr(context, &args[2])),
                Box::new(resolve_expr(context, &args[3])),
                Box::new(resolve_expr(context, &args[4])),
                Box::new(resolve_expr(context, &args[5])),
            )),
        })
    } else if args.len() < 3 {
        Some(hir::ExprKind::StartDrag {
            target: Box::new(target),
            lock,
            constraints: None,
        })
    } else {
        context.error(
            "startDrag requires 1 (target), 2 (target+lock) or 6 (target+lock+constraint) parameters.",
            span,
        );
        None
    }
}

pub(super) fn fn_stop(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::Stop)
    } else {
        context.error("Wrong number of parameters; stop requires exactly 0.", span);
        None
    }
}

pub(super) fn fn_stop_all_sounds(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::StopSounds)
    } else {
        context.error(
            "Wrong number of parameters; stopAllSounds requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_stop_drag(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::EndDrag)
    } else {
        context.error(
            "Wrong number of parameters; stopDrag requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_string(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::CastToString(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; String requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_target_path(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::GetTargetPath(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; targetPath requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_toggle_high_quality(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.is_empty() {
        Some(hir::ExprKind::ToggleQuality)
    } else {
        context.error(
            "Wrong number of parameters; toggleHighQuality requires exactly 0.",
            span,
        );
        None
    }
}

pub(super) fn fn_trace(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::Trace(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; trace requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_remove_movie_clio(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::RemoveSprite(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; removeMovieClip requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_random(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let value = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::GetRandomNumber(Box::new(value)))
    } else {
        context.error(
            "Wrong number of parameters; random requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_unload_movie(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() == 1 {
        let target = resolve_expr(context, &args[0]);
        Some(hir::ExprKind::GetUrl {
            target: Box::new(target),
            url: Box::new(hir::Expr::new(
                span,
                hir::ExprKind::Constant(hir::ConstantKind::String(String::new())),
            )),
            load_variables: false,
            load_target: true,
            method: hir::GetUrlMethod::None,
        })
    } else {
        context.error(
            "Wrong number of parameters; unloadMovie requires exactly 1.",
            span,
        );
        None
    }
}

pub(super) fn fn_get_property(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() != 2 {
        context.error(
            "Wrong number of parameters; getProperty requires exactly 2.",
            span,
        );
        return None;
    }
    let target = resolve_expr(context, &args[0]);
    let ast::ExprKind::Constant(ast::ConstantKind::Identifier(name)) = &args[1].value else {
        context.error("Property name expected in GetProperty.", args[1].span);
        return None;
    };
    let Some(property) = get_special_property(name) else {
        context.error("Property name expected in GetProperty.", args[1].span);
        return None;
    };
    Some(hir::ExprKind::GetProperty(Box::new(target), property))
}

pub(super) fn fn_set_property(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() != 3 {
        context.error(
            "Wrong number of parameters; setProperty requires exactly 3.",
            span,
        );
        return None;
    }
    let target = resolve_expr(context, &args[0]);
    let ast::ExprKind::Constant(ast::ConstantKind::Identifier(name)) = &args[1].value else {
        // [NA] I've been trying to match error messages to Flash, but... they say GetProperty here and that's just dumb. <_<
        context.error("Property name expected in SetProperty.", args[1].span);
        return None;
    };
    let Some(property) = get_special_property(name) else {
        // [NA] I've been trying to match error messages to Flash, but... they say GetProperty here and that's just dumb. <_<
        context.error("Property name expected in SetProperty.", args[1].span);
        return None;
    };
    let value = resolve_expr(context, &args[2]);
    Some(hir::ExprKind::SetProperty(
        Box::new(target),
        property,
        Box::new(value),
    ))
}

pub(super) fn fn_unload_movie_num(
    context: &mut ModuleContext,
    span: Span,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    if args.len() != 1 {
        context.error(
            "Wrong number of parameters; unloadMovieNum requires exactly 1.",
            span,
        );
        return None;
    }

    let target = resolve_expr(context, &args[0]);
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
        url: Box::new(hir::Expr::new(
            span,
            hir::ExprKind::Constant(hir::ConstantKind::String(String::new())),
        )),
        load_variables: false,
        load_target: false,
        method: hir::GetUrlMethod::None,
    })
}
