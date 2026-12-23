// SPDX-License-Identifier: LGPL-3.0-or-later
//! Structured fragments returned by graph target items.
//!
//! Every item prints by building `ash-ast` nodes
//! (`tokens()`): AS3 items carry the AS3 fragment,
//! AS2 items the AS2 fragment, and shared graph
//! items dispatch on the print context (see
//! `GraphTargetItem::tokens`). [`ItemTokens`] erases
//! which dialect a fragment belongs to so the
//! object-safe `GraphTargetItem` trait can return
//! it; composition embeds child nodes directly
//! (foreign-dialect children splice as rendered
//! placeholder text during the transition).
//!
//! The legacy plain-text variant rides along only
//! for items not yet converted; rendering any
//! fragment through `ash-print` (unwrapped) yields
//! the legacy `format!` text.

use ash_ast::as2::ast::{
    Document as As2Document, Expr as As2Expr, ExprKind as As2ExprKind, Statement as As2Statement,
    StatementKind as As2StatementKind,
};
use ash_ast::as3::ast::{
    Expr as As3Expr, ExprKind as As3ExprKind, Program as As3Program, Stmt as As3Stmt,
    StmtKind as As3StmtKind,
};

use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::model::local_data::LocalData;
use crate::graph::token_render::{
    as2_expr_text, as2_parsed_expr, as2_parsed_stmt, as2_stmt_text, as3_expr_text, as3_parsed_expr,
    as3_parsed_stmt, as3_stmt_text,
};

pub use super::token_render::{
    as2_delete_expr, as2_new_expr, as2_typeof_expr, as3_delete_expr, as3_new_expr, braced_text,
    float_literal, indent_text, quoted_string,
};

/// Dialect choice for a shared graph item: the item's own
/// dialect (`"AVM2"` / `"Action"`) wins, then the print
/// context (AS3 when an AVM2 constant pool is present).
#[must_use]
pub fn shared_is_as3(
    dialect: Option<&(dyn GraphTargetDialect + 'static)>,
    local_data: &LocalData,
) -> bool {
    match dialect.map(GraphTargetDialect::get_name) {
        Some(name) if name == "AVM2" => true,
        Some(name) if name == "Action" => false,
        _ => local_data.is_as3(),
    }
}

/// One AS3 fragment: a single expression, a single
/// statement, a statement list, or (transition only)
/// pre-rendered text.
#[derive(Debug, Clone)]
pub enum As3Fragment {
    /// Pre-rendered legacy text (unconverted items).
    Text(String),
    /// One expression.
    Expr(As3Expr),
    /// One statement.
    Stmt(Box<As3Stmt>),
    /// A statement list (block/command fragments).
    Stmts(Vec<As3Stmt>),
}

/// One AS2 fragment: a single expression, a single
/// statement, a statement list, or (transition only)
/// pre-rendered text.
#[derive(Debug, Clone)]
pub enum As2Fragment {
    /// Pre-rendered legacy text (unconverted items).
    Text(String),
    /// One expression.
    Expr(As2Expr),
    /// One statement.
    Stmt(Box<As2Statement>),
    /// A statement list (block/command fragments).
    Stmts(Vec<As2Statement>),
}

impl Default for ItemTokens {
    fn default() -> Self {
        Self::As3(As3Fragment::Text(String::new()))
    }
}

/// Structured fragment of one graph target item, in
/// either dialect.
#[derive(Debug, Clone)]
pub enum ItemTokens {
    /// AS3 fragment.
    As3(As3Fragment),
    /// AS2 fragment.
    As2(As2Fragment),
}

fn as3_fragment_is_empty(fragment: &As3Fragment) -> bool {
    match fragment {
        As3Fragment::Text(text) => text.is_empty(),
        As3Fragment::Stmts(stmts) => stmts.is_empty(),
        As3Fragment::Expr(expr) => {
            matches!(&expr.kind, As3ExprKind::Placeholder(text) if text.is_empty())
        }
        As3Fragment::Stmt(stmt) => {
            matches!(&stmt.kind, As3StmtKind::Placeholder(text) if text.is_empty())
        }
    }
}

fn as2_fragment_is_empty(fragment: &As2Fragment) -> bool {
    match fragment {
        As2Fragment::Text(text) => text.is_empty(),
        As2Fragment::Stmts(stmts) => stmts.is_empty(),
        As2Fragment::Expr(expr) => {
            matches!(&expr.value, As2ExprKind::Placeholder(text) if text.is_empty())
        }
        As2Fragment::Stmt(stmt) => {
            matches!(&stmt.value, As2StatementKind::Placeholder(text) if text.is_empty())
        }
    }
}

fn render_as3_fragment(fragment: &As3Fragment) -> String {
    match fragment {
        As3Fragment::Text(text) => text.clone(),
        As3Fragment::Expr(expr) => as3_expr_text(expr.clone()),
        As3Fragment::Stmt(stmt) => as3_stmt_text((**stmt).clone()),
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

fn render_as2_fragment(fragment: &As2Fragment) -> String {
    match fragment {
        As2Fragment::Text(text) => text.clone(),
        As2Fragment::Expr(expr) => as2_expr_text(expr.clone()),
        As2Fragment::Stmt(stmt) => as2_stmt_text((**stmt).clone()),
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

impl ItemTokens {
    /// Wraps AS3 source text (transition form for
    /// unconverted items).
    #[must_use]
    pub fn as3(text: String) -> Self {
        Self::As3(As3Fragment::Text(text))
    }

    /// Wraps AS2 source text (transition form for
    /// unconverted items).
    #[must_use]
    pub fn as2(text: String) -> Self {
        Self::As2(As2Fragment::Text(text))
    }

    /// Shared-item text in the dispatched dialect
    /// (transition form for unconverted items).
    #[must_use]
    pub fn shared(text: String, as3: bool) -> Self {
        if as3 {
            Self::As3(As3Fragment::Text(text))
        } else {
            Self::As2(As2Fragment::Text(text))
        }
    }

    /// A single AS3 literal fragment (transition form
    /// for unconverted items carrying raw source text).
    #[must_use]
    pub fn literal_as3(text: &str) -> Self {
        Self::As3(As3Fragment::Text(text.to_string()))
    }

    /// A single AS2 literal fragment (transition form
    /// for unconverted items carrying raw source text).
    #[must_use]
    pub fn literal_as2(text: &str) -> Self {
        Self::As2(As2Fragment::Text(text.to_string()))
    }

    /// One AS3 expression fragment.
    #[must_use]
    pub fn as3_expr(expr: As3Expr) -> Self {
        Self::As3(As3Fragment::Expr(expr))
    }

    /// One AS2 expression fragment.
    #[must_use]
    pub fn as2_expr(expr: As2Expr) -> Self {
        Self::As2(As2Fragment::Expr(expr))
    }

    /// One AS3 statement fragment.
    #[must_use]
    pub fn as3_stmt(stmt: As3Stmt) -> Self {
        Self::As3(As3Fragment::Stmt(Box::new(stmt)))
    }

    /// One AS2 statement fragment.
    #[must_use]
    pub fn as2_stmt(stmt: As2Statement) -> Self {
        Self::As2(As2Fragment::Stmt(Box::new(stmt)))
    }

    /// An AS3 statement-list fragment.
    #[must_use]
    pub fn as3_stmts(stmts: Vec<As3Stmt>) -> Self {
        Self::As3(As3Fragment::Stmts(stmts))
    }

    /// An AS2 statement-list fragment.
    #[must_use]
    pub fn as2_stmts(stmts: Vec<As2Statement>) -> Self {
        Self::As2(As2Fragment::Stmts(stmts))
    }

    /// Whether the fragment prints nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::As3(fragment) => as3_fragment_is_empty(fragment),
            Self::As2(fragment) => as2_fragment_is_empty(fragment),
        }
    }

    /// The source text for splicing into an AS3 parent
    /// (foreign-dialect fragments splice their rendered
    /// text, as the former text form did).
    #[must_use]
    pub fn into_as3(self) -> String {
        self.render_as3()
    }

    /// The source text for splicing into an AS2 parent.
    #[must_use]
    pub fn into_as2(self) -> String {
        self.render_as2()
    }

    /// Renders the fragment as AS3 source text.
    #[must_use]
    pub fn render_as3(&self) -> String {
        match self {
            Self::As3(fragment) => render_as3_fragment(fragment),
            Self::As2(fragment) => render_as2_fragment(fragment),
        }
    }

    /// Renders the fragment as AS2 source text.
    #[must_use]
    pub fn render_as2(&self) -> String {
        match self {
            Self::As3(fragment) => render_as3_fragment(fragment),
            Self::As2(fragment) => render_as2_fragment(fragment),
        }
    }

    /// Empty fragment in the given dialect.
    #[must_use]
    pub fn empty(as3: bool) -> Self {
        if as3 {
            Self::As3(As3Fragment::Stmts(Vec::new()))
        } else {
            Self::As2(As2Fragment::Stmts(Vec::new()))
        }
    }

    /// Whether the rendered text is empty.
    #[must_use]
    pub fn renders_empty(&self) -> bool {
        self.is_empty()
    }

    /// Append raw text to this fragment (writer-style
    /// accumulation; structured fragments demote to
    /// rendered text plus the suffix during the
    /// transition).
    pub fn append_text(&mut self, text: &str) {
        let taken = std::mem::replace(self, Self::As3(As3Fragment::Text(String::new())));
        match taken {
            Self::As3(As3Fragment::Text(mut acc)) => {
                acc.push_str(text);
                *self = Self::As3(As3Fragment::Text(acc));
            }
            Self::As2(As2Fragment::Text(mut acc)) => {
                acc.push_str(text);
                *self = Self::As2(As2Fragment::Text(acc));
            }
            Self::As3(fragment) => {
                let mut acc = render_as3_fragment(&fragment);
                acc.push_str(text);
                *self = Self::As3(As3Fragment::Text(acc));
            }
            Self::As2(fragment) => {
                let mut acc = render_as2_fragment(&fragment);
                acc.push_str(text);
                *self = Self::As2(As2Fragment::Text(acc));
            }
        }
    }

    /// This fragment as one AS3 expression (structured
    /// when the fragment is an AS3 expression or a
    /// parseable text; placeholder text otherwise).
    #[must_use]
    pub fn expr_as3(self) -> As3Expr {
        match self {
            Self::As3(As3Fragment::Expr(expr)) => expr,
            Self::As3(As3Fragment::Text(text)) => as3_parsed_expr(&text)
                .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(text))),
            Self::As3(As3Fragment::Stmts(mut stmts)) if stmts.len() == 1 => {
                match stmts.remove(0).kind {
                    As3StmtKind::Expr(expr) => expr,
                    other => As3Expr::spanless(As3ExprKind::Placeholder(as3_stmt_text(
                        As3Stmt::new(other),
                    ))),
                }
            }
            other => As3Expr::spanless(As3ExprKind::Placeholder(other.render_as3())),
        }
    }

    /// This fragment as one AS2 expression (structured
    /// when the fragment is an AS2 expression or a
    /// parseable text; placeholder text otherwise).
    #[must_use]
    pub fn expr_as2(self) -> As2Expr {
        match self {
            Self::As2(As2Fragment::Expr(expr)) => expr,
            Self::As2(As2Fragment::Text(text)) => {
                as2_parsed_expr(&text).unwrap_or_else(|| As2Expr::placeholder(text))
            }
            Self::As2(As2Fragment::Stmts(mut stmts)) if stmts.len() == 1 => {
                match stmts.remove(0).value {
                    As2StatementKind::Expr(expr) => expr,
                    other => As2Expr::placeholder(as2_stmt_text(As2Spanned::new(
                        As2Span::default(),
                        other,
                    ))),
                }
            }
            other => As2Expr::placeholder(other.render_as2()),
        }
    }

    /// This fragment as one AS3 statement.
    #[must_use]
    pub fn stmt_as3(self) -> As3Stmt {
        match self {
            Self::As3(As3Fragment::Stmt(stmt)) => *stmt,
            Self::As3(As3Fragment::Expr(expr)) => As3Stmt::new(As3StmtKind::Expr(expr)),
            Self::As3(As3Fragment::Text(text)) => as3_parsed_stmt(&text, true)
                .unwrap_or_else(|| As3Stmt::new(As3StmtKind::Placeholder(text))),
            Self::As3(As3Fragment::Stmts(mut stmts)) if stmts.len() == 1 => stmts.remove(0),
            Self::As3(As3Fragment::Stmts(stmts)) => As3Stmt::new(As3StmtKind::Block(stmts)),
            other => As3Stmt::new(As3StmtKind::Placeholder(other.render_as3())),
        }
    }

    /// This fragment as one AS2 statement.
    #[must_use]
    pub fn stmt_as2(self) -> As2Statement {
        match self {
            Self::As2(As2Fragment::Stmt(stmt)) => *stmt,
            Self::As2(As2Fragment::Expr(expr)) => As2Spanned::expr_stmt(expr),
            Self::As2(As2Fragment::Text(text)) => {
                as2_parsed_stmt(&text, true).unwrap_or_else(|| As2Statement::placeholder(text))
            }
            Self::As2(As2Fragment::Stmts(mut stmts)) if stmts.len() == 1 => stmts.remove(0),
            Self::As2(As2Fragment::Stmts(stmts)) => As2Spanned::block(stmts),
            other => As2Statement::placeholder(other.render_as2()),
        }
    }
}
