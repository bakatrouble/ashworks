//! Hoisted `var` slot collection.

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

/// One function-scoped `var` slot: name, declared type, whether it has an
/// initializer. AS3 `var` is function-scoped (hoisted), so the reference
/// assigns every slot up front and emits defaults for bare bindings at
/// method entry, before any statement (including `constructsuper`).
/// `for`-initializer bindings always take the top default as well (their
/// initializer runs again as an assignment at loop entry).
pub(in crate::emitter) struct HoistedVar {
    pub(in crate::emitter) name: ash_asc_parser::Symbol,
    pub(in crate::emitter) ty: Option<A::TypeRef>,
    pub(in crate::emitter) has_init: bool,
    pub(in crate::emitter) force_default: bool,
}

use super::probes::{contains_branch, contains_filter_expr};

/// Collect function-scoped `var` slots in source order (first declaration
/// wins): `var` statements, `for` initializers and `for-in` bindings.
/// Nested function/class/interface bodies belong to their own functions
/// and are excluded.
///
/// `in_flow` tracks definitions inside control flow (loops, `if`,
/// `try`, `switch`, `with`, labels): the reference flags those slots
/// for method-entry defaults (`node.block != null`, so the types match
/// at backwards branches). Bare blocks are transparent (they create no
/// flow joins); function top level and its bare blocks stay lazy.
///
/// `leaked` mirrors a quirk of the reference block pointer: after a
/// `for-in`/`for-each` statement, following top-level definitions in
/// the same list also see a non-null block (hence entry defaults)
/// until a branch construct resets it (probe-verified).
///
/// Formerly the hand `walk` recursion with `in_flow`/`leaked` threaded
/// as parameters; now a `Visit` whose branch arms save/restore the
/// fields at exactly the old parameter boundaries.
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive hoisted-var walk mirroring the reference scope collection"
)]
pub(in crate::emitter) fn collect_hoisted_vars(stmts: &[A::Stmt]) -> Vec<HoistedVar> {
    struct HoistedScan {
        out: Vec<HoistedVar>,
        in_flow: bool,
        leaked: bool,
    }

    impl HoistedScan {
        fn push_bindings(&mut self, bindings: &[A::VarBinding], force_default: bool) {
            for b in bindings {
                if let Some(h) = self.out.iter_mut().find(|h| h.name == b.name) {
                    // A re-declaration of the same slot (`var d = 1; var d = 2;`,
                    // or a repeated `for` initializer) forces the entry default
                    // too: the reference re-marks the slot as needing init.
                    h.force_default = true;
                    // Slot-global final typeref: the reference
                    // slot carries the first non-null compatible typeref
                    // (`FlowAnalyzer.java` `VariableBindingNode` slot
                    // creation `:3352`, compatible redeclaration
                    // `:3439-3446`), so an untyped/`*` first declaration
                    // adopts a later typed declaration's type — entry
                    // defaults and receiver seeding both read it.
                    if h.ty.as_ref().is_none_or(A::TypeRef::is_star)
                        && b.ty.as_ref().is_some_and(|t| !t.is_star())
                    {
                        h.ty.clone_from(&b.ty);
                    }
                    continue;
                }
                self.out.push(HoistedVar {
                    name: b.name,
                    ty: b.ty.clone(),
                    has_init: b.init.is_some(),
                    force_default,
                });
            }
        }

        fn in_branch(&mut self, walk: impl FnOnce(&mut Self)) {
            let saved_flow = self.in_flow;
            self.in_flow = true;
            walk(self);
            self.in_flow = saved_flow;
        }
    }

    impl<'ast> Visit<'ast> for HoistedScan {
        fn visit_var_def(&mut self, v: &'ast A::VarDef) {
            self.push_bindings(&v.bindings, self.in_flow || self.leaked);
            if v.bindings
                .iter()
                .filter_map(|b| b.init.as_ref())
                .any(contains_branch)
            {
                self.leaked = false;
            }
        }

        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                A::StmtKind::Block(ss) => {
                    for x in ss {
                        self.visit_stmt(x);
                    }
                }
                A::StmtKind::Var(v) => self.visit_var_def(v),
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.in_branch(|scan| {
                        scan.visit_stmt(then_branch);
                        if let Some(e) = else_branch {
                            scan.visit_stmt(e);
                        }
                    });
                    self.leaked = false;
                }
                A::StmtKind::While { body, .. } | A::StmtKind::DoWhile { body, .. } => {
                    self.in_branch(|scan| scan.visit_stmt(body));
                    self.leaked = false;
                }
                A::StmtKind::Labeled { body, .. } | A::StmtKind::With { body, .. } => {
                    let saved_leaked = self.leaked;
                    self.in_branch(|scan| scan.visit_stmt(body));
                    self.leaked = saved_leaked;
                }
                A::StmtKind::For { init, body, .. } => {
                    if let Some(A::ForInit::Var(v)) = init {
                        self.push_bindings(&v.bindings, self.in_flow || self.leaked);
                    }
                    self.in_branch(|scan| scan.visit_stmt(body));
                    self.leaked = false;
                }
                A::StmtKind::ForIn { binding, body, .. } => {
                    if let A::ForInBinding::Var(v) = binding {
                        self.push_bindings(&v.bindings, self.in_flow || self.leaked);
                    }
                    self.in_branch(|scan| scan.visit_stmt(body));
                    self.leaked = true;
                }
                A::StmtKind::Switch { cases, .. } => {
                    self.in_branch(|scan| {
                        for c in cases {
                            for x in &c.body {
                                scan.visit_stmt(x);
                            }
                        }
                    });
                    self.leaked = false;
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    self.in_branch(|scan| {
                        scan.visit_stmt(body);
                        for c in catches {
                            scan.visit_stmt(&c.body);
                        }
                        if let Some(f) = finally {
                            scan.visit_stmt(f);
                        }
                    });
                    self.leaked = false;
                }
                A::StmtKind::Expr(e)
                | A::StmtKind::Return { expr: Some(e), .. }
                | A::StmtKind::Throw(e)
                | A::StmtKind::DefaultXmlNamespace(e) => {
                    if contains_branch(e) {
                        self.leaked = false;
                    } else if contains_filter_expr(e) {
                        self.leaked = true;
                    }
                }
                A::StmtKind::Empty
                | A::StmtKind::Function(_)
                | A::StmtKind::Class(_)
                | A::StmtKind::Interface(_)
                | A::StmtKind::Import(_)
                | A::StmtKind::Include(_)
                | A::StmtKind::UseNamespace { .. }
                | A::StmtKind::Break { .. }
                | A::StmtKind::Continue { .. }
                | A::StmtKind::SuperCall { .. }
                | A::StmtKind::NamespaceDef { .. }
                | A::StmtKind::UsePragma(_)
                | A::StmtKind::BinaryDef(_)
                | A::StmtKind::Return { expr: None, .. }
                | A::StmtKind::RawText(_)
                | A::StmtKind::Placeholder(_)
                | A::StmtKind::Comment(_)
                | A::StmtKind::Error(_) => {}
            }
        }
    }

    let mut scan = HoistedScan {
        out: Vec::new(),
        in_flow: false,
        leaked: false,
    };
    for s in stmts {
        scan.visit_stmt(s);
    }
    scan.out
}
