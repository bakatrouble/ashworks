//! Statement dispatch and the document parser.
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2/parser/statement.rs` dispatch
//! and `.../parser/document.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository: chumsky `or`-chain
//! dispatch (first tokens are mutually exclusive, so arm order
//! only matters for the contextual `do`/`on`/`intrinsic`
//! productions, which precede the expression fallback).

use super::BP;
use super::control::{
    for_stmt, if_frame_loaded_stmt, if_stmt, switch_stmt, tell_target_stmt, try_stmt, while_stmt,
    with_stmt,
};
use super::expr::expr_parser;
use super::recover::stmt_list;
use super::simple::{
    block_stmt, break_stmt, class_stmt, continue_stmt, do_stmt, dynamic_class_stmt,
    guarded_expr_stmt, import_stmt, include_stmt, interface_stmt, intrinsic_stmt, labeled_stmt,
    pcode_stmt, return_stmt, throw_stmt, timeline_stmt, var_stmt,
};
use crate::ast::{Document, Expr, Statement};
use crate::tokens::Token;
use chumsky::prelude::*;

/// The recursive statement parser (asc-parser `stmt_parser`
/// shape): closes over the expression parser handle for bodies.
pub(crate) fn stmt_parser<'a>(expr: BP<'a, Expr>) -> BP<'a, Statement> {
    recursive::<'a, 'a, &'a [Token<'a>], Statement, crate::parser::Extra<'_>, _, _>(|stmt| {
        let stmt_b: BP<'a, Statement> = stmt.boxed();
        statement_dispatch(expr.clone(), stmt_b).boxed()
    })
    .boxed()
}

/// Statement dispatch (upstream `statement` match).
/// arms (`do`, timeline handlers, `intrinsic`) are contextual
/// identifiers tried before the expression fallback.
fn statement_dispatch<'a>(expr: BP<'a, Expr>, stmt: BP<'a, Statement>) -> BP<'a, Statement> {
    var_stmt(expr.clone())
        .or(return_stmt(expr.clone()))
        .or(throw_stmt(expr.clone()))
        .or(for_stmt(expr.clone(), stmt.clone()))
        .or(if_stmt(expr.clone(), stmt.clone()))
        .or(break_stmt())
        .or(continue_stmt())
        .or(try_stmt(stmt.clone()))
        .or(if_frame_loaded_stmt(expr.clone(), stmt.clone()))
        .or(tell_target_stmt(expr.clone(), stmt.clone()))
        .or(interface_stmt())
        .or(dynamic_class_stmt(expr.clone(), stmt.clone()))
        .or(class_stmt(expr.clone(), stmt.clone()))
        .or(while_stmt(expr.clone(), stmt.clone()))
        .or(with_stmt(expr.clone(), stmt.clone()))
        .or(switch_stmt(expr.clone(), stmt.clone()))
        .or(import_stmt())
        .or(include_stmt())
        .or(block_stmt(stmt.clone()))
        .or(pcode_stmt())
        .or(do_stmt(expr.clone(), stmt.clone()))
        .or(timeline_stmt(expr.clone(), stmt.clone()))
        .or(intrinsic_stmt(expr.clone(), stmt.clone()))
        .or(labeled_stmt(stmt.clone()))
        .or(guarded_expr_stmt(expr))
        .boxed()
}

/// Whole-document parser (upstream `document`): a top-level
/// statement list consuming the entire token stream.
pub(crate) fn document_parser<'a>() -> BP<'a, Document> {
    let stmt = stmt_parser(expr_parser());
    stmt_list(stmt, false)
        .then_ignore(end())
        .map(|statements| Document { statements })
        .boxed()
}
