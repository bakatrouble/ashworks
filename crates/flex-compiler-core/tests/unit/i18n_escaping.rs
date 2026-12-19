//! Semantic string-escaping regressions for generated bundle source.
//!
//! The generated AS is parsed with the real `asc-frontend` parser and
//! the resulting `ExprKind::Str` values are compared to the original
//! `.properties` values: observable string values must round-trip
//! (the exact escaped literal form is not pinned).

use asc_frontend::ast::expr::{Expr, ExprKind};
use asc_frontend::ast::program::PackageItem;
use asc_frontend::ast::stmt::{Stmt, StmtKind};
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
    match &stmt.kind {
        StmtKind::Block(stmts) => {
            for s in stmts {
                stmt_strings(s, out);
            }
        }
        StmtKind::Class(class) => {
            for s in &class.members {
                stmt_strings(s, out);
            }
        }
        StmtKind::Function(func) => {
            if let Some(body) = &func.body {
                for s in body {
                    stmt_strings(s, out);
                }
            }
        }
        StmtKind::Var(var) => {
            for binding in &var.bindings {
                if let Some(expr) = &binding.init {
                    expr_strings(expr, out);
                }
            }
        }
        StmtKind::Expr(expr) => expr_strings(expr, out),
        _ => {}
    }
}

/// Parse a generated bundle and return every string literal value in
/// its `getContent()` object. Emission order is not a contract, so
/// callers compare value sets.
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
    // The literal `\u0041` must survive generation + parsing as the
    // six-character text, not collapse to `A` (user decision
    // 2026-12-14). The exact escaped literal is not pinned; the
    // round-tripped value is the contract.
    let raw = r"\u0041";
    let got = generated_values(&[raw]);
    assert_ne!(
        got,
        vec!["A".to_string()],
        "must not decode as unicode escape"
    );
    assert_values(got, &[raw]);
    assert_values(generated_values(&[r"x\u00e9y"]), &[r"x\u00e9y"]);
}

#[test]
fn control_characters_keep_their_values() {
    // Every control character must survive the generated-source
    // round trip as itself (named or unicode escapes alike), never
    // as mangled literal text such as `x1X`.
    let cases = [
        "\u{0001}",
        "\u{001f}",
        "a\u{0001}b",
        "\u{0008}",
        "\u{000b}",
        "\u{000c}",
        "\n\r\t",
        // genco-as3 quoted escaping (FLEX-231 migration) spells these
        // `\u2028`/`\u2029`/`\u007f` where `escape_as_string` left them
        // raw; the decoded values must still round-trip identically.
        "\u{2028}",
        "\u{2029}",
        "\u{7f}",
    ];
    let got = generated_values(&cases);
    assert!(!got.iter().any(|v| v == "x1X" || v == "1X"), "{got:?}");
    assert_values(got, &cases);
}

#[test]
fn quote_backslash_and_unicode_still_round_trip() {
    let raw = "q\"b\\s\u{00e9}\n\u{0001}";
    assert_values(generated_values(&[raw]), &[raw]);
}
