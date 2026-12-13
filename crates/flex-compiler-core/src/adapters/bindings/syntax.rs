//! ASC syntax diagnostics for one `{expr}` / `@{expr}` binding, split
//! from `mod.rs` for the 400-line layout cap.

/// ASC syntax diagnostics for one binding expression, remapped the way
/// the reference's fragment log adapter does: the first diagnostic at
/// the binding's MXML line, the recovery cascade at the document end
/// (the generated program's EOF fragment). Empty when clean.
pub(super) fn binding_syntax(expr: &str, binding_line: u32, last_line: u32) -> Vec<(u32, String)> {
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
