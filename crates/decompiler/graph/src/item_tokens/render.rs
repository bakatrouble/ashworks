// SPDX-License-Identifier: LGPL-3.0-or-later
//! Fragment emptiness checks and unwrapped printing
//! (split from `mod` for the layout limit).

use ash_ast::as2::ast::{
    Document as As2Document, ExprKind as As2ExprKind, StatementKind as As2StatementKind,
};
use ash_ast::as2::span::Spanned as As2Spanned;
use ash_ast::as3::ast::{
    ExprKind as As3ExprKind, Program as As3Program, Stmt as As3Stmt, StmtKind as As3StmtKind,
};

use super::{As2Fragment, As3Fragment};
pub(super) fn as3_fragment_is_empty(fragment: &As3Fragment) -> bool {
    match fragment {
        As3Fragment::Stmts(stmts) => stmts.is_empty(),
        As3Fragment::Expr(expr) => {
            matches!(&expr.kind, As3ExprKind::Placeholder(text) if text.is_empty())
        }
        As3Fragment::Stmt(stmt) => {
            matches!(&stmt.kind, As3StmtKind::Placeholder(text) if text.is_empty())
        }
    }
}

pub(super) fn as2_fragment_is_empty(fragment: &As2Fragment) -> bool {
    match fragment {
        As2Fragment::Stmts(stmts) => stmts.is_empty(),
        As2Fragment::Expr(expr) => {
            matches!(&expr.value, As2ExprKind::Placeholder(text) if text.is_empty())
        }
        As2Fragment::Stmt(stmt) => {
            matches!(&stmt.value, As2StatementKind::Placeholder(text) if text.is_empty())
        }
    }
}

pub(super) fn render_as3_fragment(fragment: &As3Fragment) -> String {
    match fragment {
        As3Fragment::Expr(expr) => {
            let stmt = As3Stmt::new(As3StmtKind::Expr(expr.clone()));
            let program = As3Program::new(Vec::new(), vec![stmt]);
            let options = ash_print::as3::PrintOptions {
                max_width: usize::MAX,
                ..ash_print::as3::PrintOptions::default()
            };
            let text = ash_print::as3::print_program(&program, &options);
            let text = text.strip_suffix('\n').unwrap_or(&text);
            text.strip_suffix(';').unwrap_or(text).to_string()
        }
        As3Fragment::Stmt(stmt) => {
            let program = As3Program::new(Vec::new(), vec![(**stmt).clone()]);
            let options = ash_print::as3::PrintOptions {
                max_width: usize::MAX,
                ..ash_print::as3::PrintOptions::default()
            };
            let text = ash_print::as3::print_program(&program, &options);
            text.strip_suffix('\n').unwrap_or(&text).to_string()
        }
        As3Fragment::Stmts(stmts) => {
            let program = As3Program::new(Vec::new(), stmts.clone());
            let options = ash_print::as3::PrintOptions {
                max_width: usize::MAX,
                ..ash_print::as3::PrintOptions::default()
            };
            let text = ash_print::as3::print_program(&program, &options);
            text.strip_suffix('\n').unwrap_or(&text).to_string()
        }
    }
}

pub(super) fn render_as2_fragment(fragment: &As2Fragment) -> String {
    match fragment {
        As2Fragment::Expr(expr) => {
            let document = As2Document {
                statements: vec![As2Spanned::expr_stmt(expr.clone())],
            };
            let options = ash_print::as2::PrintOptions {
                max_width: usize::MAX,
                ..ash_print::as2::PrintOptions::default()
            };
            let text = ash_print::as2::print_document(&document, &options);
            let text = text.strip_suffix('\n').unwrap_or(&text);
            text.strip_suffix(';').unwrap_or(text).to_string()
        }
        As2Fragment::Stmt(stmt) => {
            let document = As2Document {
                statements: vec![(**stmt).clone()],
            };
            let options = ash_print::as2::PrintOptions {
                max_width: usize::MAX,
                ..ash_print::as2::PrintOptions::default()
            };
            let text = ash_print::as2::print_document(&document, &options);
            text.strip_suffix('\n').unwrap_or(&text).to_string()
        }
        As2Fragment::Stmts(stmts) => {
            let document = As2Document {
                statements: stmts.clone(),
            };
            let options = ash_print::as2::PrintOptions {
                max_width: usize::MAX,
                ..ash_print::as2::PrintOptions::default()
            };
            let text = ash_print::as2::print_document(&document, &options);
            text.strip_suffix('\n').unwrap_or(&text).to_string()
        }
    }
}
