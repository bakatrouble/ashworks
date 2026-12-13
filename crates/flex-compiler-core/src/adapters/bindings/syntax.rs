//! ASC syntax diagnostics for one `{expr}` / `@{expr}` binding, split
//! from `mod.rs` for the 400-line layout cap.

/// ASC syntax diagnostics for one binding expression, remapped the way
/// the reference's fragment log adapter does: the first diagnostic at
/// the binding's MXML line, the recovery cascade at the document end
/// (the generated program's EOF fragment). Empty when clean.
pub(super) fn binding_syntax(
    expr: &str,
    binding_line: u32,
    last_line: u32,
    two_way: bool,
) -> Vec<(u32, String)> {
    // Two-way `@{expr}` generates the expression twice as a
    // statement-position assignment target (the reverse setter and the
    // watcher expression in `_bindingsSetup`). Java ASC treats a leading
    // identifier at directive position as a namespace attribute, so two
    // adjacent identifiers `x y` report `expected a definition keyword
    // (such as function) after attribute x, not y.` in both fragments —
    // one diagnostic remapped to the binding line, one to the generated
    // program's EOF line. The one-way `{expr}` probe wraps in parentheses
    // and keeps the ordinary expression-parser wording.
    if two_way && let Some((attr, found)) = adjacent_ident_pair(expr) {
        let message = format!(
            "Syntax error: expected a definition keyword (such as function) after attribute {attr}, not {found}."
        );
        // The generated setter fragment is analyzed before the watcher
        // fragment, so the EOF-line diagnostic comes first (the harness
        // only block-sorts when every block is a bare header; these carry
        // excerpts, so source order is observable).
        return vec![(last_line, message.clone()), (binding_line, message)];
    }
    let probe = format!("({expr});");
    match asc_frontend::parser::parse_all(&probe) {
        Ok(_) => Vec::new(),
        Err(diags) => diags
            .iter()
            .enumerate()
            .map(|(order, diag)| {
                let line = if order == 0 { binding_line } else { last_line };
                (line, diag.message.clone())
            })
            .collect(),
    }
}

/// First two whitespace-separated identifier tokens of `expr`, when the
/// expression starts with adjacent identifiers (`x y`, `x y z`). Java ASC's
/// directive parser reads the first as a namespace attribute and the
/// second as the unexpected token after it; any other shape falls back to
/// the ordinary parenthesized-expression probe.
fn adjacent_ident_pair(expr: &str) -> Option<(&str, &str)> {
    let trimmed = expr.trim_start();
    let first = trimmed.split_whitespace().next()?;
    if !is_ident(first) {
        return None;
    }
    let rest = trimmed[first.len()..].trim_start();
    let second = rest.split_whitespace().next()?;
    is_ident(second).then_some((first, second))
}

fn is_ident(token: &str) -> bool {
    let mut chars = token.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}
