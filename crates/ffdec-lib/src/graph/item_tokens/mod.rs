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
    Expr as As2Expr, Statement as As2Statement, StatementKind as As2StatementKind,
};
use ash_ast::as3::ast::{
    Expr as As3Expr, ExprKind as As3ExprKind, Stmt as As3Stmt, StmtKind as As3StmtKind,
};

use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::model::local_data::{RenderState, SharedContext};
mod render;

use render::{
    as2_fragment_is_empty, as3_fragment_is_empty, render_as2_fragment, render_as3_fragment,
};

use crate::graph::token_render::{as2_parsed_expr, as3_parsed_expr};

pub use super::token_render::{
    as2_delete_expr, as2_new_expr, as2_typeof_expr, as3_delete_expr, as3_new_expr, float_literal,
    quoted_string,
};

/// Dialect choice for a shared graph item: the item's own
/// dialect (`"AVM2"` / `"Action"`) wins, then the print
/// context (AS3 when an AVM2 constant pool is present).
#[must_use]
pub fn shared_is_as3(
    dialect: Option<&(dyn GraphTargetDialect + 'static)>,
    shared: &SharedContext,
    _state: &RenderState,
) -> bool {
    match dialect.map(GraphTargetDialect::get_name) {
        Some(name) if name == "AVM2" => true,
        Some(name) if name == "Action" => false,
        _ => shared.is_as3(),
    }
}

/// One AS3 fragment: a single expression, a single
/// statement, or a statement list.
#[derive(Debug, Clone)]
pub enum As3Fragment {
    /// One expression.
    Expr(As3Expr),
    /// One statement.
    Stmt(Box<As3Stmt>),
    /// A statement list (block/command fragments).
    Stmts(Vec<As3Stmt>),
}

/// One AS2 fragment: a single expression, a single
/// statement, or a statement list.
#[derive(Debug, Clone)]
pub enum As2Fragment {
    /// One expression.
    Expr(As2Expr),
    /// One statement.
    Stmt(Box<As2Statement>),
    /// A statement list (block/command fragments).
    Stmts(Vec<As2Statement>),
}

impl Default for ItemTokens {
    fn default() -> Self {
        Self::As3(As3Fragment::Expr(As3Expr::spanless(
            As3ExprKind::Placeholder(String::new()),
        )))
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

impl ItemTokens {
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

    /// Append a raw suffix to this fragment (writer-style
    /// accumulation; structured fragments demote to a
    /// placeholder carrying rendered text plus the suffix,
    /// except statement fragments that already end with
    /// the suffix, which stay structured).
    pub fn append_suffix(&mut self, text: &str) {
        let taken = std::mem::replace(self, Self::empty(true));
        match taken {
            Self::As3(As3Fragment::Stmt(stmt)) => {
                let rendered = render_as3_fragment(&As3Fragment::Stmt(stmt.clone()));
                if text == ";" && rendered.ends_with(';') {
                    *self = Self::As3(As3Fragment::Stmt(stmt));
                } else {
                    *self = Self::as3_stmt(As3Stmt::new(As3StmtKind::Placeholder(rendered + text)));
                }
            }
            Self::As3(fragment) => {
                let mut acc = render_as3_fragment(&fragment);
                acc.push_str(text);
                *self = Self::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(acc)));
            }
            Self::As2(As2Fragment::Stmt(stmt)) => {
                let rendered = render_as2_fragment(&As2Fragment::Stmt(stmt.clone()));
                if text == ";" && rendered.ends_with(';') {
                    *self = Self::As2(As2Fragment::Stmt(stmt));
                } else {
                    *self = ItemTokens::as2_stmt(As2Statement::placeholder(rendered + text));
                }
            }
            Self::As2(fragment) => {
                let mut acc = render_as2_fragment(&fragment);
                acc.push_str(text);
                *self = ItemTokens::as2_expr(As2Expr::placeholder(acc));
            }
        }
    }

    /// AS3 expression from rendered text (parsed when it
    /// reparses byte-identically, placeholder otherwise).
    #[must_use]
    pub fn as3_parsed(text: &str) -> As3Expr {
        as3_parsed_expr(text)
            .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(text.to_string())))
    }

    /// AS2 expression from rendered text (parsed when it
    /// reparses byte-identically, placeholder otherwise).
    #[must_use]
    pub fn as2_parsed(text: &str) -> As2Expr {
        as2_parsed_expr(text).unwrap_or_else(|| As2Expr::placeholder(text.to_string()))
    }

    /// This fragment as one AS3 expression (structured
    /// when the fragment is an AS3 expression or a
    /// parseable text; placeholder text otherwise).
    #[must_use]
    pub fn expr_as3(self) -> As3Expr {
        match self {
            Self::As3(As3Fragment::Expr(expr)) => expr,
            Self::As3(As3Fragment::Stmts(mut stmts)) if stmts.len() == 1 => {
                match stmts.remove(0).kind {
                    As3StmtKind::Expr(expr) => expr,
                    other => As3Expr::spanless(As3ExprKind::Placeholder(
                        ItemTokens::as3_stmt(As3Stmt::new(other)).render_as3(),
                    )),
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
            Self::As2(As2Fragment::Stmts(mut stmts)) if stmts.len() == 1 => {
                match stmts.remove(0).value {
                    As2StatementKind::Expr(expr) => expr,
                    other => As2Expr::placeholder(
                        ItemTokens::as2_stmt(As2Spanned::new(As2Span::default(), other))
                            .render_as2(),
                    ),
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
            Self::As2(As2Fragment::Stmts(mut stmts)) if stmts.len() == 1 => stmts.remove(0),
            Self::As2(As2Fragment::Stmts(stmts)) => As2Spanned::block(stmts),
            other => As2Statement::placeholder(other.render_as2()),
        }
    }
}
