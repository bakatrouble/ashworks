//! Directly-nested function collection (declarations and expressions).

use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;

/// Enclosing catch-parameter stack (name, declared type),
/// innermost last.
pub(super) type CatchParamStack = Vec<(ash_asc_parser::Symbol, Option<A::TypeRef>)>;

/// Directly-nested functions of a body (declarations and expressions),
/// in source order. Every expression position is walked: the reference
/// builds nested methods before the enclosing body, so their indices and
/// pool entries precede it.
/// Directly-nested functions of a body, tagged with their origin:
/// `true` for function expressions, `false` for declarations. The third
/// element is the definition-site scope surplus: one per enclosing
/// `with` body or `catch` handler within the current function — the
/// reference scope chain carries a `WithBuilder`/`CatchBuilder` scope
/// there (`FlowAnalyzer` snapshots the chain for hoisted functions),
/// so a nested function's `init_scope` counts them. The fourth element
/// is the enclosing catch-parameter stack (name, declared type),
/// innermost last, so a closure defined in a handler resolves a
/// typed catch receiver through the capture stack.
///
/// Formerly the hand `collect_stmt`/`collect_expr` recursion with
/// `depth`/`extra` threaded as parameters; now a `Visit`
/// with both as fields, saved/restored at the old parameter boundaries.
#[expect(
    clippy::too_many_lines,
    reason = "visitor struct + impls nested in the entry fn, mirroring the scan-family layout"
)]
pub(super) fn collect_nested_tagged(
    stmts: &[A::Stmt],
) -> Vec<(A::FunctionDef, bool, u32, CatchParamStack)> {
    struct NestedScan {
        out: Vec<(A::FunctionDef, bool, u32, CatchParamStack)>,
        depth: u32,
        extra: u32,
        catch_params: CatchParamStack,
    }

    impl NestedScan {
        fn collect_selector(&mut self, sel: &A::Selector) {
            match &sel.kind {
                A::SelectorKind::Computed(e) => self.visit_expr(e),
                A::SelectorKind::Qualified(q) => self.collect_qualified(q),
                A::SelectorKind::Descendants(inner) | A::SelectorKind::NullCond(inner) => {
                    self.collect_selector_inner(inner);
                }
                A::SelectorKind::Filter(es) => {
                    for e in es {
                        self.visit_expr(e);
                    }
                }
                A::SelectorKind::ApplyType(_) | A::SelectorKind::Name(_) => {}
            }
        }

        fn collect_selector_inner(&mut self, sel: &A::SelectorKind) {
            match sel {
                A::SelectorKind::Computed(e) => self.visit_expr(e),
                A::SelectorKind::Qualified(q) => self.collect_qualified(q),
                A::SelectorKind::Descendants(next) | A::SelectorKind::NullCond(next) => {
                    self.collect_selector_inner(next);
                }
                A::SelectorKind::Filter(es) => {
                    for e in es {
                        self.visit_expr(e);
                    }
                }
                A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => {}
            }
        }

        fn collect_qualified(&mut self, q: &A::Qualified) {
            if let Some(x) = &q.qualifier {
                self.visit_expr(x);
            }
            if let Some(k) = &q.computed {
                self.visit_expr(k);
            }
        }

        fn binding_inits(&mut self, bindings: &[A::VarBinding]) {
            for b in bindings {
                if let Some(e) = &b.init {
                    self.visit_expr(e);
                }
            }
        }
    }

    impl<'ast> Visit<'ast> for NestedScan {
        #[expect(
            clippy::too_many_lines,
            reason = "one match arm per statement/expression shape mirroring the reference AST walk"
        )]
        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                A::StmtKind::Function(f) => {
                    if self.depth == 0 {
                        self.out
                            .push((f.clone(), false, self.extra, self.catch_params.clone()));
                    }
                }
                A::StmtKind::Block(ss) => {
                    for x in ss {
                        self.visit_stmt(x);
                    }
                }
                A::StmtKind::Expr(e)
                | A::StmtKind::Return { expr: Some(e), .. }
                | A::StmtKind::Throw(e)
                | A::StmtKind::DefaultXmlNamespace(e)
                | A::StmtKind::NamespaceDef { value: Some(e), .. } => {
                    self.visit_expr(e);
                }
                A::StmtKind::Var(v) => self.binding_inits(&v.bindings),
                A::StmtKind::If {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    self.visit_expr(cond);
                    self.depth += 1;
                    self.visit_stmt(then_branch);
                    if let Some(e) = else_branch {
                        self.visit_stmt(e);
                    }
                    self.depth -= 1;
                }
                A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { body, cond } => {
                    self.visit_expr(cond);
                    self.depth += 1;
                    self.visit_stmt(body);
                    self.depth -= 1;
                }
                A::StmtKind::For {
                    init,
                    cond,
                    step,
                    body,
                } => {
                    match init {
                        Some(A::ForInit::Var(v)) => self.binding_inits(&v.bindings),
                        Some(A::ForInit::Expr(e)) => self.visit_expr(e),
                        None => {}
                    }
                    if let Some(c) = cond {
                        self.visit_expr(c);
                    }
                    if let Some(st) = step {
                        self.visit_expr(st);
                    }
                    self.depth += 1;
                    self.visit_stmt(body);
                    self.depth -= 1;
                }
                A::StmtKind::ForIn {
                    binding,
                    target,
                    body,
                    ..
                } => {
                    if let A::ForInBinding::Var(v) = binding {
                        self.binding_inits(&v.bindings);
                    }
                    self.visit_expr(target);
                    self.depth += 1;
                    self.visit_stmt(body);
                    self.depth -= 1;
                }
                A::StmtKind::Switch { scrutinee, cases } => {
                    self.visit_expr(scrutinee);
                    for c in cases {
                        if let Some(v) = &c.value {
                            self.visit_expr(v);
                        }
                        self.depth += 1;
                        for x in &c.body {
                            self.visit_stmt(x);
                        }
                        self.depth -= 1;
                    }
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    self.depth += 1;
                    self.visit_stmt(body);
                    for c in catches {
                        self.extra += 1;
                        self.catch_params
                            .push((c.param.name, c.param.ty.clone().filter(|t| !t.is_star())));
                        self.visit_stmt(&c.body);
                        self.catch_params.pop();
                        self.extra -= 1;
                    }
                    if let Some(f) = finally {
                        self.visit_stmt(f);
                    }
                    self.depth -= 1;
                }
                A::StmtKind::SuperCall { args, .. } => {
                    for a in args {
                        self.visit_expr(a);
                    }
                }
                A::StmtKind::With { target, body } => {
                    self.visit_expr(target);
                    self.depth += 1;
                    self.extra += 1;
                    self.visit_stmt(body);
                    self.depth -= 1;
                    self.extra -= 1;
                }
                A::StmtKind::Labeled { body, .. } => self.visit_stmt(body),
                A::StmtKind::Empty
                | A::StmtKind::Class(_)
                | A::StmtKind::Interface(_)
                | A::StmtKind::Import(_)
                | A::StmtKind::Include(_)
                | A::StmtKind::UseNamespace { .. }
                | A::StmtKind::Break { .. }
                | A::StmtKind::Continue { .. }
                | A::StmtKind::NamespaceDef { value: None, .. }
                | A::StmtKind::UsePragma(_)
                | A::StmtKind::BinaryDef(_)
                | A::StmtKind::Return { expr: None, .. }
                | A::StmtKind::RawText(_)
                | A::StmtKind::Placeholder(_)
                | A::StmtKind::Comment(_)
                | A::StmtKind::Error(_) => {}
            }
        }

        fn visit_expr(&mut self, e: &'ast A::Expr) {
            match &e.kind {
                A::ExprKind::Function(f) => {
                    self.out
                        .push(((**f).clone(), true, self.extra, self.catch_params.clone()));
                }
                A::ExprKind::Array(items)
                | A::ExprKind::Paren(items)
                | A::ExprKind::Vector { items, .. } => {
                    for x in items {
                        self.visit_expr(x);
                    }
                }
                A::ExprKind::Object(fields) => {
                    for (_, v) in fields {
                        self.visit_expr(v);
                    }
                }
                A::ExprKind::Member { base, selector } => {
                    self.visit_expr(base);
                    self.collect_selector(selector);
                }
                A::ExprKind::Qualified(q) => self.collect_qualified(q),
                A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                    self.visit_expr(callee);
                    for a in args {
                        self.visit_expr(a);
                    }
                }
                A::ExprKind::PseudoCall { args, .. } => {
                    for a in args {
                        self.visit_expr(a);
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
                | A::ExprKind::Coerce { expr: x, .. } => {
                    self.visit_expr(x);
                }
                A::ExprKind::Xml { root, .. } => {
                    for x in root.holes() {
                        self.visit_expr(x);
                    }
                }
                A::ExprKind::Null
                | A::ExprKind::Bool(_)
                | A::ExprKind::Number(_)
                | A::ExprKind::Str(_)
                | A::ExprKind::Regex { .. }
                | A::ExprKind::Undefined
                | A::ExprKind::NaN
                | A::ExprKind::DecimalNaN
                | A::ExprKind::Decimal(_)
                | A::ExprKind::RawText(_)
                | A::ExprKind::Placeholder(_)
                | A::ExprKind::Error(_)
                | A::ExprKind::This
                | A::ExprKind::Super
                | A::ExprKind::Ident(_)
                | A::ExprKind::Iterator(_) => {}
            }
        }
    }

    let mut scan = NestedScan {
        out: Vec::new(),
        depth: 0,
        extra: 0,
        catch_params: Vec::new(),
    };
    for s in stmts {
        scan.visit_stmt(s);
    }
    scan.out
}
