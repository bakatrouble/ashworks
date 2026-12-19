//! Hoisted `var` slot collection.

use asc_parser::ast as A;
use asc_parser::visit::Visit;

/// One function-scoped `var` slot: name, declared type, whether it has an
/// initializer. AS3 `var` is function-scoped (hoisted), so the reference
/// assigns every slot up front and emits defaults for bare bindings at
/// method entry, before any statement (including `constructsuper`).
/// `for`-initializer bindings always take the top default as well (their
/// initializer runs again as an assignment at loop entry).
pub(in crate::emitter) struct HoistedVar {
    pub(in crate::emitter) name: String,
    pub(in crate::emitter) ty: Option<A::TypeExpression>,
    pub(in crate::emitter) has_init: bool,
    pub(in crate::emitter) force_default: bool,
}

/// Expression probe: does `e` contain a branch construct (ternary or
/// `&&`/`||`) outside nested function bodies? (Formerly the hand
/// `contains_branch` recursion.)
#[derive(Default)]
struct BranchProbe {
    found: bool,
}

impl<'ast> Visit<'ast> for BranchProbe {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        if self.found {
            return;
        }
        match &e.kind {
            A::ExprKind::Conditional { .. } => self.found = true,
            A::ExprKind::Binary { op, left, right } => {
                if matches!(op, A::BinOp::And | A::BinOp::Or) {
                    self.found = true;
                } else {
                    self.visit_expr(left);
                    self.visit_expr(right);
                }
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.visit_expr(v);
                }
            }
            A::ExprKind::Vector { items, .. } => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Member { base, selector } => {
                self.visit_expr(base);
                match &selector.kind {
                    A::SelectorKind::Computed(x) => self.visit_expr(x),
                    A::SelectorKind::Filter(es) => {
                        for x in es {
                            self.visit_expr(x);
                        }
                    }
                    A::SelectorKind::Descendants(inner) => match &**inner {
                        A::SelectorKind::Computed(x) => self.visit_expr(x),
                        A::SelectorKind::Filter(es) => {
                            for x in es {
                                self.visit_expr(x);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.visit_expr(callee);
                for x in args {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.visit_expr(target);
                self.visit_expr(value);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.visit_expr(operand),
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.visit_expr(x);
                    }
                }
            }
            A::ExprKind::Null
            | A::ExprKind::Bool(_)
            | A::ExprKind::Number(_)
            | A::ExprKind::Str(_)
            | A::ExprKind::Regex { .. }
            | A::ExprKind::Error(_)
            | A::ExprKind::This
            | A::ExprKind::Super
            | A::ExprKind::Function(_)
            | A::ExprKind::Ident(_)
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Iterator(_) => {}
        }
    }
}

fn contains_branch(e: &A::Expr) -> bool {
    let mut probe = BranchProbe::default();
    probe.visit_expr(e);
    probe.found
}

/// Expression probe: does `e` contain a filter selector on a member
/// chain rooted in `e`? (Selector sub-expressions other than the base
/// chain are not descended, mirroring the hand recursion.)
#[derive(Default)]
struct FilterProbe {
    found: bool,
}

impl<'ast> Visit<'ast> for FilterProbe {
    fn visit_expr(&mut self, e: &'ast A::Expr) {
        if self.found {
            return;
        }
        match &e.kind {
            A::ExprKind::Member { base, selector } => {
                if matches!(selector.kind, A::SelectorKind::Filter(_)) {
                    self.found = true;
                } else {
                    self.visit_expr(base);
                }
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                for x in items {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Object(fields) => {
                for (_, v) in fields {
                    self.visit_expr(v);
                }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                self.visit_expr(callee);
                for x in args {
                    self.visit_expr(x);
                }
            }
            A::ExprKind::Assign { target, value, .. } => {
                self.visit_expr(target);
                self.visit_expr(value);
            }
            A::ExprKind::Binary { left, right, .. } => {
                self.visit_expr(left);
                self.visit_expr(right);
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => self.visit_expr(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                self.visit_expr(cond);
                self.visit_expr(then_branch);
                self.visit_expr(else_branch);
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => self.visit_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
            A::ExprKind::Xml { parts, .. } => {
                for p in parts {
                    if let A::XmlPart::Expr(x) = p {
                        self.visit_expr(x);
                    }
                }
            }
            A::ExprKind::Null
            | A::ExprKind::Bool(_)
            | A::ExprKind::Number(_)
            | A::ExprKind::Str(_)
            | A::ExprKind::Regex { .. }
            | A::ExprKind::Error(_)
            | A::ExprKind::This
            | A::ExprKind::Super
            | A::ExprKind::Function(_)
            | A::ExprKind::Ident(_)
            | A::ExprKind::Qualified(_)
            | A::ExprKind::Vector { .. }
            | A::ExprKind::Iterator(_) => {}
        }
    }
}

fn contains_filter_expr(e: &A::Expr) -> bool {
    let mut probe = FilterProbe::default();
    probe.visit_expr(e);
    probe.found
}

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
/// until a branch construct (`if`, loop, `switch`, `try`, or a
/// ternary/`&&`/`||` in an expression statement) resets it.
/// Verified against `-optimize=false` probes.
///
/// Formerly the hand `walk` recursion with `in_flow`/`leaked` threaded
/// as parameters; now a `Visit` whose branch arms save/restore the
/// fields at exactly the old parameter boundaries (FLEX-291 S1).
#[allow(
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
                    continue;
                }
                self.out.push(HoistedVar {
                    name: b.name.clone(),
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
