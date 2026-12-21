// SPDX-License-Identifier: LGPL-3.0-or-later
//! Plain-text IR printer (AS3 forms): every
//! expression/statement printer is a method of
//! [`Printer`] returning rendered source text.
//! This replaced the genco token-stream printer with
//! the same output text built by `format!` (the AS2
//! genericity of the old `Syntax` trait had no live
//! instantiation and was dropped).

use super::super::names::PrintCtx;

/// Prefix every line of `text` with `levels` of
/// four-space indent (including the first line).
pub(super) fn indent_all(text: &str, levels: usize) -> String {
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

/// `{ ... }` block text for a statement list body:
/// `{}` when empty, else `{\n<indented>\n}` (the old
/// genco template rendering).
pub(super) fn braced(body: &str) -> String {
    if body.is_empty() {
        "{}".to_string()
    } else {
        format!("{{\n{}\n}}", indent_all(body, 1))
    }
}

/// One `catch` clause for [`Printer::try_`].
pub struct CatchClause<'a> {
    /// Variable name.
    pub name: &'a str,
    /// Type (`None` prints the empty type, as the old
    /// AS3 catch header did).
    pub ty: Option<&'a str>,
    /// Handler body text.
    pub body: &'a str,
}

/// Prints IR nodes as AS3 source text.
pub struct Printer<'a> {
    pub(super) ctx: &'a PrintCtx,
}

impl<'a> Printer<'a> {
    /// A printer over the naming context `ctx`.
    #[must_use]
    pub fn new(ctx: &'a PrintCtx) -> Self {
        Self { ctx }
    }

    /// `inner` in parentheses when `wrap`, else unchanged.
    pub(super) fn group_if(wrap: bool, inner: String) -> String {
        if wrap { format!("({inner})") } else { inner }
    }

    /// `[items]`.
    pub(super) fn array_text(items: &[String]) -> String {
        format!("[{}]", items.join(", "))
    }

    /// `callee(args)`.
    pub(super) fn call_text(callee: &str, args: &[String]) -> String {
        format!("{callee}({})", args.join(", "))
    }

    /// Comma-separated items.
    pub(super) fn comma_text(items: &[String]) -> String {
        items.join(", ")
    }

    /// `cond ? then : else` with grouped operands.
    pub(super) fn conditional_text(cond: &str, then_: &str, else_: &str) -> String {
        format!("({cond}) ? ({then_}) : ({else_})")
    }

    /// `(inner)`.
    pub(super) fn group_text(inner: &str) -> String {
        format!("({inner})")
    }

    /// `base[index]` with grouped base.
    pub(super) fn index_text(base: &str, index: &str) -> String {
        format!("({base})[{index}]")
    }

    /// `base.name` with grouped base.
    pub(super) fn member_text(base: &str, name: &str) -> String {
        format!("({base}).{name}")
    }

    /// `new callee(args)`.
    pub(super) fn new_text(callee: &str, args: &[String]) -> String {
        format!("new {callee}({})", args.join(", "))
    }

    /// `{key: value, ...}` object literal.
    pub(super) fn object_text(fields: &[(String, String)]) -> String {
        let parts: Vec<String> = fields
            .iter()
            .map(|(key, value)| format!("{key}: {value}"))
            .collect();
        format!("{{{}}}", parts.join(", "))
    }

    /// `operand op`.
    pub(super) fn postfix_text(operand: &str, op: &str) -> String {
        format!("{operand}{op}")
    }

    /// `op operand` (grouped operand; word operators
    /// keep their separator).
    pub(super) fn prefix_text(op: &str, operand: &str) -> String {
        if matches!(op, "++" | "--") {
            format!("{op}{operand}")
        } else if matches!(op, "typeof" | "delete" | "void") {
            format!("{op} ({operand})")
        } else {
            format!("{op}({operand})")
        }
    }

    /// `break` with optional label.
    pub(super) fn break_(label: Option<&str>) -> String {
        match label {
            Some(label) => format!("break {label};"),
            None => "break;".to_string(),
        }
    }

    /// `// text` comment.
    pub(super) fn comment(text: &str) -> String {
        format!("// {text}")
    }

    /// `continue` with optional label.
    pub(super) fn continue_(label: Option<&str>) -> String {
        match label {
            Some(label) => format!("continue {label};"),
            None => "continue;".to_string(),
        }
    }

    /// `do { body } while (cond);`.
    pub(super) fn do_while(body: &str, cond: &str) -> String {
        format!("do {} while ({cond});", braced(body))
    }

    /// Expression statement with semicolon.
    pub(super) fn expr_stmt(expr: &str) -> String {
        format!("{expr};")
    }

    /// `for (binding in collection) { body }` (`each`
    /// adds the `each` keyword).
    pub(super) fn for_in_text(binding: &str, collection: &str, each: bool, body: &str) -> String {
        if each {
            format!("for each ({binding} in {collection}) {}", braced(body))
        } else {
            format!("for ({binding} in {collection}) {}", braced(body))
        }
    }

    /// `for (init; cond; step) { body }`.
    pub(super) fn for_(init: &str, cond: &str, step: &str, body: &str) -> String {
        format!("for ({init}; {cond}; {step}) {}", braced(body))
    }

    /// `if (cond) { then } [else { else }]`.
    pub(super) fn if_(cond: &str, then_: &str, else_: Option<&str>) -> String {
        let mut out = format!("if ({cond}) {}", braced(then_));
        if let Some(else_body) = else_ {
            use std::fmt::Write as _;
            let _ = write!(out, " else {}", braced(else_body));
        }
        out
    }

    /// `label: item`.
    pub(super) fn label_prefix(label: &str, item: &str) -> String {
        format!("{label}: {item}")
    }

    /// `return [value];`.
    pub(super) fn return_(value: Option<&str>) -> String {
        match value {
            Some(value) => format!("return {value};"),
            None => "return;".to_string(),
        }
    }

    /// Statements separated by newlines.
    pub(super) fn sequence(items: &[String]) -> String {
        items.join("\n")
    }

    /// Standalone block.
    pub(super) fn braced_block(body: &str) -> String {
        braced(body)
    }

    /// `switch (value) { case ... }`.
    pub(super) fn switch(value: &str, cases: &[(Option<String>, String)]) -> String {
        if cases.is_empty() {
            return format!("switch ({value}) {{}}");
        }
        let case_strs: Vec<String> = cases
            .iter()
            .map(|(case_value, body)| {
                let label = match case_value {
                    Some(value) => format!("case {value}:"),
                    None => "default:".to_string(),
                };
                if body.is_empty() {
                    format!("    {label}")
                } else {
                    format!("    {label}\n{}", indent_all(body, 2))
                }
            })
            .collect();
        format!("switch ({value}) {{\n{}\n}}", case_strs.join("\n"))
    }

    /// `throw value;`.
    pub(super) fn throw(value: &str) -> String {
        format!("throw {value};")
    }

    /// `try { body } catch (...) { ... } [finally { ... }]`.
    pub(super) fn try_(body: &str, catches: &[CatchClause<'_>], finally: Option<&str>) -> String {
        use std::fmt::Write as _;
        let mut out = format!("try {}", braced(body));
        for catch in catches {
            let ty = catch.ty.unwrap_or_default();
            let _ = write!(out, " catch ({}:{ty}) {}", catch.name, braced(catch.body));
        }
        if let Some(finally_body) = finally {
            let _ = write!(out, " finally {}", braced(finally_body));
        }
        out
    }

    /// `while (cond) { body }`.
    pub(super) fn while_(cond: &str, body: &str) -> String {
        format!("while ({cond}) {}", braced(body))
    }

    /// `with (target) { body }`.
    pub(super) fn with(target: &str, body: &str) -> String {
        format!("with ({target}) {}", braced(body))
    }
}
