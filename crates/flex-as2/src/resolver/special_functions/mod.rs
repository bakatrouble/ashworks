//! Resolver: legacy special-function calls → HIR ops (46 names).
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2/resolver/special_functions.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): crate-local imports.

use crate::resolver::ModuleContext;
use crate::span::Span;
use crate::{ast, hir};

mod early;
mod mid;
mod more;
mod more2;

use self::early::{
    fn_call_frame, fn_chr, fn_duplicate_movie_clip, fn_eval, fn_get_timer, fn_get_url,
    fn_get_version, fn_goto_and_play, fn_goto_and_stop, fn_load_movie, fn_load_movie_num,
    fn_load_variables, fn_mbchr,
};
use self::mid::{
    fn_int, fn_length, fn_load_variables_num, fn_mblength, fn_mbord, fn_mbsubstring, fn_substring,
};
use self::more::{
    fn_fscommand, fn_next_frame, fn_next_scene, fn_number, fn_ord, fn_play, fn_prev_frame,
    fn_prev_scene, fn_print, fn_print_as_bitmap, fn_print_as_bitmap_num, fn_print_num,
};
use self::more2::{
    fn_get_property, fn_random, fn_remove_movie_clio, fn_set_property, fn_start_drag, fn_stop,
    fn_stop_all_sounds, fn_stop_drag, fn_string, fn_target_path, fn_toggle_high_quality, fn_trace,
    fn_unload_movie, fn_unload_movie_num,
};

pub(crate) fn resolve_special_call(
    context: &mut ModuleContext,
    span: Span,
    name: &str,
    args: &[ast::Expr],
) -> Option<hir::ExprKind> {
    match name.to_ascii_lowercase().as_str() {
        "call" => fn_call_frame(context, span, args),
        "chr" => fn_chr(context, span, args),
        "duplicatemovieclip" => fn_duplicate_movie_clip(context, span, args),
        "eval" => fn_eval(context, span, args),
        "fscommand" => fn_fscommand(context, span, args),
        "getproperty" => fn_get_property(context, span, args),
        "gettimer" => fn_get_timer(context, span, args),
        "geturl" => fn_get_url(context, span, args),
        "getversion" => fn_get_version(context, span, args),
        "gotoandplay" => fn_goto_and_play(context, span, args),
        "gotoandstop" => fn_goto_and_stop(context, span, args),
        "int" => fn_int(context, span, args),
        "length" => fn_length(context, span, args),
        "loadmovie" => fn_load_movie(context, span, args),
        "loadmovienum" => fn_load_movie_num(context, span, args),
        "loadvariables" => fn_load_variables(context, span, args),
        "loadvariablesnum" => fn_load_variables_num(context, span, args),
        "mbchr" => fn_mbchr(context, span, args),
        "mblength" => fn_mblength(context, span, args),
        "mbord" => fn_mbord(context, span, args),
        "mbsubstring" => fn_mbsubstring(context, span, args),
        "nextframe" => fn_next_frame(context, span, args),
        "nextscene" => fn_next_scene(context, span, args),
        "number" => fn_number(context, span, args),
        "ord" => fn_ord(context, span, args),
        "play" => fn_play(context, span, args),
        "prevframe" => fn_prev_frame(context, span, args),
        "prevscene" => fn_prev_scene(context, span, args),
        "print" => fn_print(context, span, args),
        "printasbitmap" => fn_print_as_bitmap(context, span, args),
        "printasbitmapnum" => fn_print_as_bitmap_num(context, span, args),
        "printnum" => fn_print_num(context, span, args),
        "random" => fn_random(context, span, args),
        "removemovieclip" => fn_remove_movie_clio(context, span, args),
        "setproperty" => fn_set_property(context, span, args),
        "startdrag" => fn_start_drag(context, span, args),
        "stop" => fn_stop(context, span, args),
        "stopallsounds" => fn_stop_all_sounds(context, span, args),
        "stopdrag" => fn_stop_drag(context, span, args),
        "string" => fn_string(context, span, args),
        "substring" => fn_substring(context, span, args),
        "targetpath" => fn_target_path(context, span, args),
        "togglehighquality" => fn_toggle_high_quality(context, span, args),
        "trace" => fn_trace(context, span, args),
        "unloadmovie" => fn_unload_movie(context, span, args),
        "unloadmovienum" => fn_unload_movie_num(context, span, args),
        _ => None,
    }
}

pub(super) fn get_method(
    context: &mut ModuleContext,
    method: &ast::Expr,
) -> Option<hir::GetUrlMethod> {
    let span = method.span;
    let ast::Expr {
        value: ast::ExprKind::Constant(ast::ConstantKind::String(method)),
        ..
    } = method
    else {
        context.error("Method name must be GET or POST.", span);
        return None;
    };
    match method.to_ascii_lowercase().as_str() {
        "get" => Some(hir::GetUrlMethod::Get),
        "post" => Some(hir::GetUrlMethod::Post),
        _ => {
            context.error("Method name must be GET or POST.", span);
            None
        }
    }
}

pub(super) fn get_bounds_type(
    context: &mut ModuleContext,
    name: &ast::Expr,
) -> Option<&'static str> {
    let span = name.span;
    let ast::Expr {
        value: ast::ExprKind::Constant(ast::ConstantKind::String(name)),
        ..
    } = name
    else {
        context.error("Bounds type must be bmovie, bframe or bmax.", span);
        return None;
    };
    match name.to_ascii_lowercase().as_str() {
        "bmax" => Some("#bmax"),
        "bframe" => Some("#bframe"),
        "bmovie" => Some(""),
        _ => {
            context.error("Bounds type must be bmovie, bframe or bmax.", span);
            None
        }
    }
}
