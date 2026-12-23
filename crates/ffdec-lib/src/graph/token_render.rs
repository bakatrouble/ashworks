// SPDX-License-Identifier: LGPL-3.0-or-later
//! Text rendering for graph target items (split from
//! `item_tokens` for the layout limit): quoted
//! literals, float spellings, indent/brace
//! composition, expression/statement printing through
//! `ash-print`, and parse-back structuralization of
//! rendered texts.

use ash_ast::as2::ast::{
    BinaryOperator, Document as As2Document, Expr as As2Expr, ExprKind as As2ExprKind,
    Statement as As2Statement, StatementKind as As2StatementKind,
};
use ash_ast::as2::span::{Span as As2Span, Spanned as As2Spanned};
use ash_ast::as3::ast::{
    AssignOp, Expr as As3Expr, ExprKind as As3ExprKind, Program as As3Program, Stmt as As3Stmt,
    StmtKind as As3StmtKind, TypeRef,
};

use crate::flash::ecma::number_to_string;
use crate::graph::item_tokens::ItemTokens;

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

/// Float literal spelling (Java `FloatItem` print: ECMA
/// number text plus the `f` suffix when finite).
#[must_use]
pub fn float_literal(value: f64) -> String {
    if value.is_finite() {
        format!("{}f", number_to_string(value))
    } else {
        number_to_string(value)
    }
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

/// AS2 statement text rendered through `ash-print`
/// (trailing newline stripped, `;` kept as printed).
#[must_use]
pub fn as2_stmt_text(stmt: As2Statement) -> String {
    let document = As2Document {
        statements: vec![stmt],
    };
    let options = ash_print::as2::PrintOptions {
        max_width: usize::MAX,
        ..ash_print::as2::PrintOptions::default()
    };
    let text = ash_print::as2::print_document(&document, &options);
    text.strip_suffix('\n').unwrap_or(&text).to_string()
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

/// Parse a rendered AS2 statement text into a structured
/// node when it reparses (as exactly one statement) and
/// reprints byte-identically.
#[must_use]
pub fn as2_parsed_stmt(text: &str, semi: bool) -> Option<As2Statement> {
    let mut source = text.to_string();
    if semi && !source.ends_with(';') {
        source.push(';');
    }
    let document = ash_as2::parse_document(&source, ash_as2::FileId::new(0), None).ok()?;
    if document.statements.len() != 1 {
        return None;
    }
    let stmt = document.statements.into_iter().next()?;
    let printed = as2_stmt_text(stmt.clone());
    let mut expected = text.to_string();
    if semi && !expected.ends_with(';') {
        expected.push(';');
    }
    if printed == expected {
        Some(stmt)
    } else {
        None
    }
}

/// `delete <inner>` AS2 expression (parsed operand,
/// placeholder fallback for unparseable text).
#[must_use]
pub fn as2_delete_expr(inner: &str) -> As2Expr {
    let operand = as2_parsed_expr(inner).unwrap_or_else(|| As2Expr::placeholder(inner.to_string()));
    As2Spanned::new(As2Span::default(), As2ExprKind::Delete(Box::new(operand)))
}

/// `typeof <inner>` AS2 expression, parenthesizing the
/// operand when requested.
#[must_use]
pub fn as2_typeof_expr(inner: &str, parenthesized: bool) -> As2Expr {
    let operand = as2_parsed_expr(inner).unwrap_or_else(|| As2Expr::placeholder(inner.to_string()));
    let operand = if parenthesized {
        As2Spanned::new(
            As2Span::default(),
            As2ExprKind::Parenthesis(Box::new(operand)),
        )
    } else {
        operand
    };
    As2Spanned::new(As2Span::default(), As2ExprKind::TypeOf(Box::new(operand)))
}

/// `new <head>(<joined_args>)` AS2 expression (the
/// argument list arrives pre-joined and rides as one
/// placeholder operand until graph items carry
/// argument nodes, preserving the legacy joining
/// spelling).
#[must_use]
pub fn as2_new_expr(head: &str, joined_args: &str) -> As2Expr {
    let callee = as2_parsed_expr(head).unwrap_or_else(|| As2Expr::placeholder(head.to_string()));
    As2Spanned::new(
        As2Span::default(),
        As2ExprKind::New {
            name: Box::new(callee),
            args: vec![As2Expr::placeholder(joined_args.to_string())],
        },
    )
}

/// Printed AS3 type text as a structured
/// [`ash_ast::as3::ast::TypeRef`] when the structured
/// form reprints byte-identically; otherwise the
/// verbatim raw form.
#[must_use]
pub fn as3_type_ref(text: &str) -> TypeRef {
    let ty = TypeRef::from_printed_spanless(text);
    let printed = if ty.nullable {
        format!("{}?", ty.qualified())
    } else {
        ty.qualified()
    };
    if printed == text {
        ty
    } else {
        TypeRef::raw_spanless(text)
    }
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

/// AS3 statement text rendered through `ash-print`
/// (trailing newline stripped, `;` kept as printed).
#[must_use]
pub fn as3_stmt_text(stmt: As3Stmt) -> String {
    let program = As3Program::new(Vec::new(), vec![stmt]);
    let options = ash_print::as3::PrintOptions {
        max_width: usize::MAX,
        ..ash_print::as3::PrintOptions::default()
    };
    let text = ash_print::as3::print_program(&program, &options);
    text.strip_suffix('\n').unwrap_or(&text).to_string()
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

/// Parse a rendered AS3 statement text into a structured
/// node when it reparses (as exactly one statement) and
/// reprints byte-identically (with the legacy `;`
/// termination for `semi` texts).
#[must_use]
pub fn as3_parsed_stmt(text: &str, semi: bool) -> Option<As3Stmt> {
    let mut source = text.to_string();
    if semi && !source.ends_with(';') {
        source.push(';');
    }
    let program = ash_asc_parser::parser::parse(&source).ok()?;
    if !program.packages.is_empty() || program.statements.len() != 1 {
        return None;
    }
    let stmt = program.statements.into_iter().next()?;
    let printed = as3_stmt_text(stmt.clone());
    let mut expected = text.to_string();
    if semi && !expected.ends_with(';') {
        expected.push(';');
    }
    if printed == expected {
        Some(stmt)
    } else {
        None
    }
}

/// `delete <inner>` AS3 expression (parsed operand,
/// placeholder fallback for unparseable text).
#[must_use]
pub fn as3_delete_expr(inner: &str) -> As3Expr {
    let operand = as3_parsed_expr(inner)
        .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(inner.to_string())));
    As3Expr::spanless(As3ExprKind::Delete(Box::new(operand)))
}

/// Optional AS3 fragment as an expression (empty
/// placeholder when the child item is missing).
#[must_use]
pub fn as3_option_expr(tokens: Option<ItemTokens>) -> As3Expr {
    tokens.map_or_else(
        || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
        ItemTokens::expr_as3,
    )
}

/// Optional AS2 fragment as an expression (empty
/// placeholder when the child item is missing).
#[must_use]
pub fn as2_option_expr(tokens: Option<ItemTokens>) -> As2Expr {
    tokens.map_or_else(|| As2Expr::placeholder(String::new()), ItemTokens::expr_as2)
}

/// AS2 assignment operator for a typed compound
/// operator (base and `*Assign` spellings both map to
/// the `*Assign` node form; `None` otherwise).
#[must_use]
pub fn as2_assign_operator(operator: BinaryOperator) -> Option<BinaryOperator> {
    Some(match operator {
        BinaryOperator::Assign => BinaryOperator::Assign,
        BinaryOperator::Add | BinaryOperator::AddAssign => BinaryOperator::AddAssign,
        BinaryOperator::Sub | BinaryOperator::SubAssign => BinaryOperator::SubAssign,
        BinaryOperator::Multiply | BinaryOperator::MultiplyAssign => BinaryOperator::MultiplyAssign,
        BinaryOperator::Divide | BinaryOperator::DivideAssign => BinaryOperator::DivideAssign,
        BinaryOperator::Modulo | BinaryOperator::ModuloAssign => BinaryOperator::ModuloAssign,
        BinaryOperator::BitAnd | BinaryOperator::BitAndAssign => BinaryOperator::BitAndAssign,
        BinaryOperator::BitOr | BinaryOperator::BitOrAssign => BinaryOperator::BitOrAssign,
        BinaryOperator::BitXor | BinaryOperator::BitXorAssign => BinaryOperator::BitXorAssign,
        BinaryOperator::BitShiftLeft | BinaryOperator::BitShiftLeftAssign => {
            BinaryOperator::BitShiftLeftAssign
        }
        BinaryOperator::BitShiftRight | BinaryOperator::BitShiftRightAssign => {
            BinaryOperator::BitShiftRightAssign
        }
        BinaryOperator::BitShiftRightUnsigned | BinaryOperator::BitShiftRightUnsignedAssign => {
            BinaryOperator::BitShiftRightUnsignedAssign
        }
        _ => return None,
    })
}

/// AS3 assignment operator for a typed compound
/// operator (base and `*Assign` spellings both map;
/// `None` for non-assignment operators).
#[must_use]
pub fn as3_assign_op(operator: BinaryOperator) -> Option<AssignOp> {
    Some(match operator {
        BinaryOperator::Assign => AssignOp::Eq,
        BinaryOperator::Add | BinaryOperator::AddAssign => AssignOp::Plus,
        BinaryOperator::Sub | BinaryOperator::SubAssign => AssignOp::Minus,
        BinaryOperator::Multiply | BinaryOperator::MultiplyAssign => AssignOp::Star,
        BinaryOperator::Divide | BinaryOperator::DivideAssign => AssignOp::Slash,
        BinaryOperator::Modulo | BinaryOperator::ModuloAssign => AssignOp::Percent,
        BinaryOperator::BitAnd | BinaryOperator::BitAndAssign => AssignOp::Amp,
        BinaryOperator::BitOr | BinaryOperator::BitOrAssign => AssignOp::Pipe,
        BinaryOperator::BitXor | BinaryOperator::BitXorAssign => AssignOp::Caret,
        BinaryOperator::BitShiftLeft | BinaryOperator::BitShiftLeftAssign => AssignOp::Shl,
        BinaryOperator::BitShiftRight | BinaryOperator::BitShiftRightAssign => AssignOp::Shr,
        BinaryOperator::BitShiftRightUnsigned | BinaryOperator::BitShiftRightUnsignedAssign => {
            AssignOp::ShrU
        }
        _ => return None,
    })
}

/// `new <head>(<joined_args>)` AS3 expression
/// (arguments pre-joined, riding as one placeholder
/// operand until graph items carry argument nodes).
#[must_use]
pub fn as3_new_expr(head: &str, joined_args: &str) -> As3Expr {
    let callee = as3_parsed_expr(head)
        .unwrap_or_else(|| As3Expr::spanless(As3ExprKind::Placeholder(head.to_string())));
    As3Expr::spanless(As3ExprKind::New {
        callee: Box::new(callee),
        args: vec![As3Expr::spanless(As3ExprKind::Placeholder(
            joined_args.to_string(),
        ))],
    })
}
