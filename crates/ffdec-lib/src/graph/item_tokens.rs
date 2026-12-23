// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dialect-erased plain text returned by graph target
//! items.
//!
//! Every item prints by producing source text directly
//! (`format!` composition in each item's `tokens()`):
//! AS3 items carry the AS3 variant, AS2 items the AS2
//! variant, and shared graph items dispatch on the
//! print context (see `GraphTargetItem::tokens`).
//! [`ItemTokens`] erases which dialect a text belongs
//! to so the object-safe `GraphTargetItem` trait can
//! return it; composition splices child text verbatim
//! (the former genco foreign-dialect render-then-literal
//! fallback produces the same text).

/// Dialect choice for a shared graph item: the item's own
/// dialect (`"AVM2"` / `"Action"`) wins, then the print
/// context (AS3 when an AVM2 constant pool is present).
use ash_ast::as2::ast::{
    Document as As2Document, Expr as As2Expr, ExprKind as As2ExprKind,
    StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{
    Expr as As3Expr, ExprKind as As3ExprKind, Program as As3Program, Stmt as As3Stmt,
    StmtKind as As3StmtKind,
};

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::model::local_data::LocalData;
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

impl Default for ItemTokens {
    fn default() -> Self {
        Self::As3(String::new())
    }
}

/// Source text of one graph target item, in either
/// dialect.
#[derive(Debug, Clone)]
pub enum ItemTokens {
    /// AS3 source text.
    As3(String),
    /// AS2 source text.
    As2(String),
}

impl ItemTokens {
    /// Wraps AS3 source text.
    #[must_use]
    pub fn as3(text: String) -> Self {
        Self::As3(text)
    }

    /// Wraps AS2 source text.
    #[must_use]
    pub fn as2(text: String) -> Self {
        Self::As2(text)
    }

    /// Shared-item text in the dispatched dialect.
    #[must_use]
    pub fn shared(text: String, as3: bool) -> Self {
        if as3 {
            Self::As3(text)
        } else {
            Self::As2(text)
        }
    }

    /// A single AS3 literal fragment (raw source text).
    #[must_use]
    pub fn literal_as3(text: &str) -> Self {
        Self::As3(text.to_string())
    }

    /// A single AS2 literal fragment (raw source text).
    #[must_use]
    pub fn literal_as2(text: &str) -> Self {
        Self::As2(text.to_string())
    }

    /// Whether the text is empty: the item printed
    /// nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::As3(text) | Self::As2(text) => text.is_empty(),
        }
    }

    /// The source text for splicing into an AS3 parent
    /// (foreign-dialect text splices verbatim, as the
    /// former render-then-literal conversion did).
    #[must_use]
    pub fn into_as3(self) -> String {
        match self {
            Self::As3(text) | Self::As2(text) => text,
        }
    }

    /// The source text for splicing into an AS2 parent.
    #[must_use]
    pub fn into_as2(self) -> String {
        match self {
            Self::As3(text) | Self::As2(text) => text,
        }
    }

    /// Renders the tree as AS3 source text.
    #[must_use]
    pub fn render_as3(&self) -> String {
        match self {
            Self::As3(text) | Self::As2(text) => text.clone(),
        }
    }

    /// Renders the tree as AS2 source text.
    #[must_use]
    pub fn render_as2(&self) -> String {
        match self {
            Self::As3(text) | Self::As2(text) => text.clone(),
        }
    }

    /// Empty text in the given dialect.
    #[must_use]
    pub fn empty(as3: bool) -> Self {
        if as3 {
            Self::As3(String::new())
        } else {
            Self::As2(String::new())
        }
    }

    /// Whether the rendered text is empty.
    #[must_use]
    pub fn renders_empty(&self) -> bool {
        self.is_empty()
    }
}

/// AS3/AS2 quoted string literal (the former genco
/// `write_quoted` escape spellings, identical in both
/// language crates): control chars as `\u00xx`,
/// U+2028/U+2029 escaped.
#[must_use]
pub fn quoted_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Prefix every line of `text` with `levels` of
/// four-space indent (including the first line).
#[must_use]
pub fn indent_text(text: &str, levels: usize) -> String {
    if text.is_empty() {
        return String::new();
    }
    let base = "    ".repeat(levels);
    let mut out = String::with_capacity(text.len() + base.len());
    for (index, part) in text.split_inclusive('\n').enumerate() {
        if index == 0 || !part.starts_with('\n') {
            out.push_str(&base);
        }
        out.push_str(part);
    }
    out
}

/// AS2 expression text rendered through `ash-print`
/// (statement-wrapped, trailing `;` and newline stripped).
#[must_use]
pub fn as2_expr_text(expr: As2Expr) -> String {
    let stmt = As2Spanned::expr_stmt(expr);
    let document = As2Document {
        statements: vec![stmt],
    };
    let options = ash_print::as2::PrintOptions {
        max_width: usize::MAX,
        ..ash_print::as2::PrintOptions::default()
    };
    let text = ash_print::as2::print_document(&document, &options);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.strip_suffix(';').unwrap_or(text).to_string()
}

/// Parse a rendered AS2 expression text into a
/// structured node when it reparses and reprints
/// byte-identically.
#[must_use]
pub fn as2_parsed_expr(text: &str) -> Option<As2Expr> {
    let mut source = text.to_string();
    source.push(';');
    let document = ash_as2::parse_document(&source, ash_as2::FileId::new(0), None).ok()?;
    let stmt = document.statements.first()?;
    let expr = match &stmt.value {
        As2StatementKind::Expr(expr) => expr.clone(),
        _ => return None,
    };
    if as2_expr_text(expr.clone()) == text {
        Some(expr)
    } else {
        None
    }
}

/// Parse a rendered AS3 expression text into a
/// structured node when it reparses and reprints
/// byte-identically.
#[must_use]
pub fn as3_parsed_expr(text: &str) -> Option<As3Expr> {
    let mut source = text.to_string();
    source.push(';');
    let program = ash_asc_parser::parser::parse(&source).ok()?;
    let stmt = program.statements.first()?;
    let expr = match &stmt.kind {
        As3StmtKind::Expr(expr) => expr.clone(),
        _ => return None,
    };
    if as3_expr_text(expr.clone()) == text {
        Some(expr)
    } else {
        None
    }
}

/// `delete <inner>` AS2 text through the AST printer.
#[must_use]
pub fn as2_delete_text(inner: &str) -> String {
    let operand = as2_parsed_expr(inner).unwrap_or_else(|| As2Expr::placeholder(inner.to_string()));
    as2_expr_text(As2Spanned::new(
        As2Span::default(),
        As2ExprKind::Delete(Box::new(operand)),
    ))
}

/// `typeof <inner>` AS2 text through the AST printer,
/// parenthesizing the operand when requested.
#[must_use]
pub fn as2_typeof_text(inner: &str, parenthesized: bool) -> String {
    let operand = as2_parsed_expr(inner).unwrap_or_else(|| As2Expr::placeholder(inner.to_string()));
    let operand = if parenthesized {
        As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Parenthesis(Box::new(operand)),
        )
    } else {
        operand
    };
    as2_expr_text(As2Spanned::new(
        As2Span::default(),
        As2ExprKind::TypeOf(Box::new(operand)),
    ))
}

/// `new <head>(<joined_args>)` AS2 text through the AST
/// printer (the argument list arrives pre-joined and
/// rides as one placeholder operand until graph items
/// carry argument nodes, preserving the legacy joining
/// spelling).
#[must_use]
pub fn as2_new_text(head: &str, joined_args: &str) -> String {
    let callee = as2_parsed_expr(head).unwrap_or_else(|| As2Expr::placeholder(head.to_string()));
    as2_expr_text(As2Spanned::new(
        As2Span::default(),
        As2ExprKind::New {
            name: Box::new(callee),
            args: vec![As2Expr::placeholder(joined_args.to_string())],
        },
    ))
}

/// AS3 expression text rendered through `ash-print`
/// (statement-wrapped, trailing `;` and newline stripped).
#[must_use]
pub fn as3_expr_text(expr: As3Expr) -> String {
    let stmt = As3Stmt::new(As3StmtKind::Expr(expr));
    let program = As3Program::new(Vec::new(), vec![stmt]);
    let options = ash_print::as3::PrintOptions {
        max_width: usize::MAX,
        ..ash_print::as3::PrintOptions::default()
    };
    let text = ash_print::as3::print_program(&program, &options);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.strip_suffix(';').unwrap_or(text).to_string()
}

/// `delete <inner>` AS3 text through the AST printer.
#[must_use]
pub fn as3_delete_text(inner: &str) -> String {
    let operand = as3_parsed_expr(inner)
        .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(inner.to_string())));
    as3_expr_text(As3Expr::spanless(As3ExprKind::Delete(Box::new(operand))))
}

/// `new <head>(<joined_args>)` AS3 text through the AST
/// printer (arguments pre-joined, riding as one
/// placeholder operand until graph items carry
/// argument nodes).
#[must_use]
pub fn as3_new_text(head: &str, joined_args: &str) -> String {
    let callee = as3_parsed_expr(head)
        .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(head.to_string())));
    as3_expr_text(As3Expr::spanless(As3ExprKind::New {
        callee: Box::new(callee),
        args: vec![As3Expr::spanless(As3ExprKind::Placeholder(
            joined_args.to_string(),
        ))],
    }))
}

/// `{ ... }` block text: `{}` when empty, else
/// `{\n<indented>\n}` (the former genco block rendering).
#[must_use]
pub fn braced_text(body: &str) -> String {
    if body.is_empty() {
        "{}".to_string()
    } else {
        format!("{{\n{}\n}}", indent_text(body, 1))
    }
}
