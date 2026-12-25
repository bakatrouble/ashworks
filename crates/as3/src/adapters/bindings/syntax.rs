//! ASC syntax diagnostics for one `{expr}` / `@{expr}` binding, split
//! from `mod.rs` for the 400-line layout cap.

use ash_asc_parser::diag::AscCode;

/// One ASC syntax diagnostic for a binding probe: remapped MXML line,
/// message, and the typed metadata the parser stamped.
pub(super) struct BindingSyntax {
    pub(super) line: u32,
    pub(super) message: String,
    pub(super) code: AscCode,
    pub(super) found: Option<char>,
}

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
) -> Vec<BindingSyntax> {
    let mut out: Vec<BindingSyntax> = Vec::new();
    let push =
        |out: &mut Vec<BindingSyntax>, line: u32, diag: ash_asc_parser::parser::ParseError| {
            out.push(BindingSyntax {
                line,
                message: diag.message,
                code: diag.code,
                found: diag.found,
            });
        };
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
                    push(&mut out, line, diag);
                }
            }
        }
    } else if let Err(diags) = ash_asc_parser::parser::parse_all(&format!("({expr});")) {
        for (order, diag) in diags.into_iter().enumerate() {
            let line = if order == 0 { binding_line } else { last_line };
            push(&mut out, line, diag);
        }
    }
    out
}
