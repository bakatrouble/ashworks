//! ASC syntax diagnostics for one `{expr}` / `@{expr}` binding, split
//! from `mod.rs` for the 400-line layout cap.

/// ASC syntax diagnostics for one binding expression, remapped the way
/// the reference's fragment log adapter does: a one-way binding reports
/// its first diagnostic at the binding's MXML line and the recovery
/// cascade at the document end (the generated program's EOF fragment).
/// Empty when clean.
///
/// A one-way binding's source expression reaches ASC inside parentheses
/// (`({expr});`). A two-way binding generates two further fragments from
/// the same expression: the primary source expression (EOF-mapped) and
/// the reversed destination assignment / two-way setter
/// `expr = _sourceFunctionReturnValue` (binding-line-mapped)
/// (`ImplementationGenerator.java:806`, `:2279`, each parsed by
/// `AbstractSyntaxTreeUtil.parseExpression` at `:1302-1305`). The
/// reference logs the EOF fragment first, so each broken two-way
/// expression reports twice, in that order.
pub(super) fn binding_syntax(
    expr: &str,
    binding_line: u32,
    last_line: u32,
    two_way: bool,
) -> Vec<(u32, String)> {
    let mut out: Vec<(u32, String)> = Vec::new();
    if two_way {
        for (probe, line) in [
            (expr.to_string(), last_line),
            (
                format!("{expr} = _sourceFunctionReturnValue;"),
                binding_line,
            ),
        ] {
            if let Err(diags) = ash_asc_parser::parser::parse_all(&probe) {
                for diag in diags {
                    out.push((line, diag.message));
                }
            }
        }
    } else if let Err(diags) = ash_asc_parser::parser::parse_all(&format!("({expr});")) {
        for (order, diag) in diags.into_iter().enumerate() {
            let line = if order == 0 { binding_line } else { last_line };
            out.push((line, diag.message));
        }
    }
    out
}
