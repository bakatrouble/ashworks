//! Validate walker: table-driven builtin arity (FLEX-328).
//!
//! Split from `walk_call` for the 400-line layout cap; verdicts read
//! `BUILTIN_CALLS` (`typed::builtin_calls`) with the same texts and
//! spans as the signature-based `check_arity`
//! (`ConstantEvaluator.java:2182-2197`).

use asc_parser::ast::Expr;
use asc_parser::lexer::Span;

use super::walk::Walker;

impl Walker<'_, '_> {
    /// Table-driven builtin arity (`BUILTIN_CALLS`, FLEX-328): same
    /// texts and spans as `check_arity`
    /// (`ConstantEvaluator.java:2182-2197`).
    pub(crate) fn check_builtin_arity(
        &mut self,
        row: &crate::typed::BuiltinCall,
        callee_span: Span,
        args: &[Expr],
    ) {
        if !self.checks.strict {
            return;
        }
        use crate::typed::builtin_calls::ArityViolation;
        let nargs = u32::try_from(args.len()).unwrap_or(u32::MAX);
        match row.violation(nargs) {
            Some(ArityViolation::TooMany) => {
                let span = args[row.excess_index()].span;
                self.checks.push(
                    span,
                    format!(
                        "Incorrect number of arguments.  Expected no more than {}.",
                        row.max_args.unwrap_or(0)
                    ),
                    self.out,
                );
            }
            Some(ArityViolation::TooFew) => {
                let span = args.first().map_or(callee_span, |a| a.span);
                self.checks.push(
                    span,
                    format!("Incorrect number of arguments.  Expected {}.", row.min_args),
                    self.out,
                );
            }
            None => {}
        }
    }
}

/// Whether `text` carries a named import of `name` (`import a.b.name;`
/// or a bare `import name;`): such a binding shadows the global
/// builtin for the table check (conservative: only ever suppresses).
pub(crate) fn imports_name(text: &str, name: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim().trim_end_matches(';').trim_end();
        let Some(rest) = line.strip_prefix("import ") else {
            return false;
        };
        let rest = rest.trim_end();
        rest == name
            || rest
                .strip_suffix(name)
                .is_some_and(|head| head.ends_with('.'))
    })
}
