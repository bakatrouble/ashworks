//! Semantic string-escaping regressions for generated bundle source.
//!
//! The generated AS is parsed with the real `asc-frontend` parser and
//! the resulting `ExprKind::Str` values are compared to the original
//! `.properties` values: observable string values must round-trip even
//! where Java's `StringUtils.formatString` emits a different literal.

use asc_frontend::ast::expr::{Expr, ExprKind};
use asc_frontend::ast::program::PackageItem;
use asc_frontend::ast::stmt::Stmt;
use flex_compiler_core::adapters::{PropEntry, PropValue, emit_bundle_source_typed};

fn expr_strings(expr: &Expr, out: &mut Vec<String>) {
    match &expr.kind {
        ExprKind::Str(s) => out.push(s.clone()),
        ExprKind::Object(fields) => {
            for (_, val) in fields {
                expr_strings(val, out);
            }
        }
        ExprKind::Box(e) | ExprKind::Coerce { expr: e, .. } | ExprKind::ToObject(e) => {
            expr_strings(e, out);
        }
        _ => {}
    }
}

fn stmt_strings(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::Block(stmts) => {
            for s in stmts {
                stmt_strings(s, out);
            }
        }
        Stmt::Class(class) => {
            for s in &class.members {
                stmt_strings(s, out);
            }
        }
        Stmt::Function(func) => {
            if let Some(body) = &func.body {
                for s in body {
                    stmt_strings(s, out);
                }
            }
        }
        Stmt::Var(var) => {
            for binding in &var.bindings {
                if let Some(expr) = &binding.init {
                    expr_strings(expr, out);
                }
            }
        }
        Stmt::Expr(expr) => expr_strings(expr, out),
        _ => {}
    }
}

/// Parse a generated bundle and return every string literal value in
/// its `getContent()` object. Emission reorders keys by the JDK
/// `ConcurrentHashMap` iteration order, so callers compare value sets.
fn generated_values(values: &[&str]) -> Vec<String> {
    let entries: Vec<PropEntry> = values
        .iter()
        .enumerate()
        .map(|(i, value)| PropEntry {
            key: format!("k{i}"),
            value: PropValue::Text((*value).to_string()),
            raw: (*value).to_string(),
            line: u32::try_from(i + 1).unwrap_or(u32::MAX),
        })
        .collect();
    let code =
        emit_bundle_source_typed("", "core", &[("en_US".to_string(), entries)], false, false);
    let program = asc_frontend::parser::parse(&code).expect("generated source must parse");
    let mut all = Vec::new();
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                stmt_strings(stmt, &mut all);
            }
        }
    }
    assert_eq!(all.len(), values.len(), "parsed {all:?}");
    all
}

fn assert_values(got: Vec<String>, want: &[&str]) {
    let mut got = got;
    let mut want: Vec<String> = want.iter().map(ToString::to_string).collect();
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn literal_backslash_before_u_keeps_its_value() {
    // Java formatString leaves the backslash single here, which the
    // ASC scanner then decodes as a unicode escape (`A`). The port must
    // preserve the literal `\u0041` instead (user decision 2026-12-14).
    let raw = r"\u0041";
    assert_eq!(escape(raw), r"\\u0041");
    assert_values(generated_values(&[raw]), &[raw]);
    assert_values(generated_values(&[r"x\u00e9y"]), &[r"x\u00e9y"]);
}

#[test]
fn control_characters_keep_their_values() {
    // Java's formatString emits `\x<N>X` for unmapped controls, which
    // ASC reads as literal text (`x1X`, `1X`). Named \b/\f/\v escapes
    // are valid ASC but were missing from our lexer. All must survive
    // the generated-source round trip.
    let cases = [
        "\u{0001}",
        "\u{001f}",
        "a\u{0001}b",
        "\u{0008}",
        "\u{000b}",
        "\u{000c}",
        "\n\r\t",
    ];
    assert_values(generated_values(&cases), &cases);
}

#[test]
fn quote_backslash_and_unicode_still_round_trip() {
    let raw = "q\"b\\s\u{00e9}\n\u{0001}";
    assert_values(generated_values(&[raw]), &[raw]);
}

fn escape(value: &str) -> String {
    flex_compiler_core::adapters::escape_as_string(value)
}
