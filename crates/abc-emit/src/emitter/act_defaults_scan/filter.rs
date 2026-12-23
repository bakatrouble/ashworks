//! Filter-touch entry defaults: vars referenced by a filter inside
//! a var initializer (see `filter_default_names`).

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

use super::idents::{IdentCollector, predicate_refs_declared};
use super::probes::{contains_filter, expr_has_function, stmt_is_empty};
use std::collections::HashSet;

/// Declared vars a filter inside a var initializer touches: every
/// declared identifier referenced in that initializer (filter base
/// and predicate names), plus the initialized variable itself only
/// when the predicate references a declared local or the binding sits
/// in a nested block (probe-verified: a top-level filter result with
/// a constant predicate gets no entry default). Statement-position
/// filters pull in nothing here (see `flip_default_names`).
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive expression walk mirroring the reference AST"
)]
pub(in super::super) fn filter_default_names(
    body: &[A::Stmt],
    declared: &HashSet<Symbol>,
) -> HashSet<Symbol> {
    struct FilterScan<'a> {
        declared: &'a HashSet<Symbol>,
        out: HashSet<Symbol>,
        depth: usize,
        activated: bool,
    }

    impl<'ast> Visit<'ast> for FilterScan<'_> {
        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                // Only filters inside var initializers pull in defaults
                // (verified: statement-position filters do not).
                A::StmtKind::Var(v) => {
                    for b in &v.bindings {
                        if let Some(e) = &b.init {
                            let has_filter = contains_filter(e);
                            if has_filter {
                                // The result var defaults when no
                                // activator preceded this initializer.
                                if self.declared.contains(&b.name)
                                    && (self.depth >= 1
                                        || !self.activated
                                        || predicate_refs_declared(e, self.declared))
                                {
                                    self.out.insert(b.name);
                                }
                                let mut collector = IdentCollector {
                                    declared: self.declared,
                                    out: &mut self.out,
                                };
                                collector.visit_expr(e);
                            }
                            if has_filter || expr_has_function(e) {
                                self.activated = true;
                            }
                        }
                    }
                }
                A::StmtKind::Block(ss) => {
                    self.depth += 1;
                    for x in ss {
                        self.visit_stmt(x);
                    }
                    self.depth -= 1;
                }
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.depth += 1;
                    self.visit_stmt(then_branch);
                    if let Some(e) = else_branch {
                        self.visit_stmt(e);
                    }
                    self.depth -= 1;
                }
                A::StmtKind::For { body, .. } | A::StmtKind::While { body, .. } => {
                    self.depth += 1;
                    self.visit_stmt(body);
                    self.depth -= 1;
                }
                A::StmtKind::Try {
                    catches, finally, ..
                } => {
                    if finally.is_some() || catches.iter().any(|c| !stmt_is_empty(&c.body)) {
                        self.activated = true;
                    }
                }
                A::StmtKind::With { .. } | A::StmtKind::Function(_) => {
                    self.activated = true;
                }
                A::StmtKind::Expr(e) => {
                    if contains_filter(e) || expr_has_function(e) {
                        self.activated = true;
                    }
                }
                A::StmtKind::Empty
                | A::StmtKind::Class(_)
                | A::StmtKind::Interface(_)
                | A::StmtKind::Import(_)
                | A::StmtKind::Include(_)
                | A::StmtKind::UseNamespace { .. }
                | A::StmtKind::Break { .. }
                | A::StmtKind::Continue { .. }
                | A::StmtKind::DoWhile { .. }
                | A::StmtKind::ForIn { .. }
                | A::StmtKind::Switch { .. }
                | A::StmtKind::Return { .. }
                | A::StmtKind::Throw(_)
                | A::StmtKind::Labeled { .. }
                | A::StmtKind::SuperCall { .. }
                | A::StmtKind::DefaultXmlNamespace(_)
                | A::StmtKind::NamespaceDef { .. }
                | A::StmtKind::UsePragma(_)
                | A::StmtKind::BinaryDef(_)
                | A::StmtKind::RawText(_)
                | A::StmtKind::Placeholder(_)
                | A::StmtKind::Comment(_)
                | A::StmtKind::Error(_) => {}
            }
        }
    }

    let mut scan = FilterScan {
        declared,
        out: HashSet::new(),
        depth: 0,
        activated: false,
    };
    for s in body {
        scan.visit_stmt(s);
    }
    scan.out
}
