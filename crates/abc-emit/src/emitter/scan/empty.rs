//! Empty-block predicate for the try-activation trigger
//! (split from `scan/mod.rs` for the line cap;).

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

/// Whether a statement carries no handler work for the try-activation
/// trigger: only (nested) empty blocks qualify. An `Empty` statement
/// (`;`, or a stripped bare `trace(...)`) still counts as a statement
/// in the reference and activates — probe-verified (`catch {}` and
/// `catch { {} }` stay register-mode; `catch { ; }` activates).
pub(super) fn stmt_is_empty(s: &A::Stmt) -> bool {
    #[derive(Default)]
    struct EmptyProbe {
        empty: bool,
    }
    impl<'ast> Visit<'ast> for EmptyProbe {
        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                A::StmtKind::Block(ss) => {
                    for x in ss {
                        self.visit_stmt(x);
                    }
                }
                A::StmtKind::Empty
                | A::StmtKind::Expr(_)
                | A::StmtKind::Var(_)
                | A::StmtKind::Function(_)
                | A::StmtKind::Class(_)
                | A::StmtKind::Interface(_)
                | A::StmtKind::Import(_)
                | A::StmtKind::Include(_)
                | A::StmtKind::UseNamespace { .. }
                | A::StmtKind::Break { .. }
                | A::StmtKind::Continue { .. }
                | A::StmtKind::If { .. }
                | A::StmtKind::While { .. }
                | A::StmtKind::DoWhile { .. }
                | A::StmtKind::For { .. }
                | A::StmtKind::ForIn { .. }
                | A::StmtKind::Switch { .. }
                | A::StmtKind::Try { .. }
                | A::StmtKind::Return { .. }
                | A::StmtKind::Throw(_)
                | A::StmtKind::Labeled { .. }
                | A::StmtKind::SuperCall { .. }
                | A::StmtKind::With { .. }
                | A::StmtKind::DefaultXmlNamespace(_)
                | A::StmtKind::NamespaceDef { .. }
                | A::StmtKind::UsePragma(_)
                | A::StmtKind::BinaryDef(_)
                | A::StmtKind::RawText(_)
                | A::StmtKind::Placeholder(_)
                | A::StmtKind::Comment(_)
                | A::StmtKind::Error(_) => {
                    self.empty = false;
                }
            }
        }
    }
    let mut probe = EmptyProbe { empty: true };
    probe.visit_stmt(s);
    probe.empty
}
