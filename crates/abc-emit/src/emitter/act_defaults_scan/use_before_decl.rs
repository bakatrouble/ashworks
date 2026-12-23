//! Source-order use-before-declaration scan (see `mod` docs).

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;
use std::collections::HashSet;

/// Declared vars loaded before their declaration point in textual
/// execution order (nested function bodies excluded): the reference
/// flags those slots `needsInit` (`usedBeforeInitialized`).
///
/// Formerly the hand `walk_stmts`/`walk_stmt`/`walk_expr` recursion
///: `declared`/`init`/`out` are visitor fields and
/// statement lists walk in `(stmt_span, index)` order exactly as the
/// hand `walk_stmts` sorted them.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::match_same_arms,
    reason = "exhaustive source-order walk mirroring the reference AST traversal"
)]
pub(in super::super) fn use_before_decl_names(
    body: &[A::Stmt],
    declared: &HashSet<Symbol>,
    params: &[A::Param],
) -> HashSet<Symbol> {
    fn stmt_span(s: &A::Stmt) -> usize {
        match &s.kind {
            A::StmtKind::Var(v) => v.span.offset,
            A::StmtKind::Function(f) => f.span.offset,
            A::StmtKind::Expr(e) => e.span.offset,
            A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e) => e.span.offset,
            A::StmtKind::If { cond, .. } => cond.span.offset,
            A::StmtKind::While { cond, .. } => cond.span.offset,
            A::StmtKind::DoWhile { cond, .. } => cond.span.offset,
            A::StmtKind::For {
                cond, step, init, ..
            } => {
                if let Some(A::ForInit::Var(v)) = init {
                    v.span.offset
                } else if let Some(A::ForInit::Expr(e)) = init {
                    e.span.offset
                } else if let Some(c) = cond {
                    c.span.offset
                } else if let Some(st) = step {
                    st.span.offset
                } else {
                    usize::MAX
                }
            }
            A::StmtKind::ForIn { target, .. } => target.span.offset,
            A::StmtKind::Switch { scrutinee, .. } => scrutinee.span.offset,
            A::StmtKind::Try { .. } | A::StmtKind::Labeled { .. } => usize::MAX,
            A::StmtKind::With { target, .. } => target.span.offset,
            A::StmtKind::SuperCall { args, .. } => {
                args.first().map_or(usize::MAX, |e| e.span.offset)
            }
            A::StmtKind::NamespaceDef { span, .. }
            | A::StmtKind::Break { span, .. }
            | A::StmtKind::Continue { span, .. }
            | A::StmtKind::UseNamespace { span, .. } => span.offset,
            A::StmtKind::Block(_)
            | A::StmtKind::Empty
            | A::StmtKind::Class(_)
            | A::StmtKind::Interface(_)
            | A::StmtKind::Import(_)
            | A::StmtKind::Include(_)
            | A::StmtKind::UsePragma(_)
            | A::StmtKind::BinaryDef(_)
            | A::StmtKind::Return { expr: None, .. }
            | A::StmtKind::RawText(_)
            | A::StmtKind::Placeholder(_)
            | A::StmtKind::Comment(_)
            | A::StmtKind::Error(_) => usize::MAX,
        }
    }

    struct UseBeforeDeclScan<'a> {
        declared: &'a HashSet<Symbol>,
        init: HashSet<Symbol>,
        out: HashSet<Symbol>,
    }

    impl UseBeforeDeclScan<'_> {
        fn walk_sorted(&mut self, stmts: &[A::Stmt]) {
            let mut order: Vec<usize> = (0..stmts.len()).collect();
            order.sort_by_key(|&i| (stmt_span(&stmts[i]), i));
            for i in order {
                self.visit_stmt(&stmts[i]);
            }
        }
    }

    impl<'ast> Visit<'ast> for UseBeforeDeclScan<'_> {
        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                A::StmtKind::Var(v) => {
                    for b in &v.bindings {
                        if let Some(e) = &b.init {
                            self.visit_expr(e);
                        }
                        self.init.insert(b.name);
                    }
                }
                A::StmtKind::Function(f) => {
                    if let Some(n) = &f.name {
                        self.init.insert(*n);
                    }
                }
                A::StmtKind::Block(ss) => self.walk_sorted(ss),
                A::StmtKind::If {
                    cond,
                    then_branch,
                    else_branch,
                } => {
                    self.visit_expr(cond);
                    self.visit_stmt(then_branch);
                    if let Some(e) = else_branch {
                        self.visit_stmt(e);
                    }
                }
                A::StmtKind::While { cond, body } => {
                    self.visit_expr(cond);
                    self.visit_stmt(body);
                }
                A::StmtKind::DoWhile { body, cond } => {
                    self.visit_stmt(body);
                    self.visit_expr(cond);
                }
                A::StmtKind::For {
                    init: for_init,
                    cond,
                    step,
                    body,
                } => {
                    match for_init {
                        Some(A::ForInit::Var(v)) => {
                            for b in &v.bindings {
                                if let Some(e) = &b.init {
                                    self.visit_expr(e);
                                }
                                self.init.insert(b.name);
                            }
                        }
                        Some(A::ForInit::Expr(e)) => self.visit_expr(e),
                        None => {}
                    }
                    if let Some(c) = cond {
                        self.visit_expr(c);
                    }
                    self.visit_stmt(body);
                    if let Some(st) = step {
                        self.visit_expr(st);
                    }
                }
                A::StmtKind::ForIn {
                    binding,
                    target,
                    body,
                    ..
                } => {
                    self.visit_expr(target);
                    if let A::ForInBinding::Var(v) = binding {
                        for b in &v.bindings {
                            self.init.insert(b.name);
                        }
                    }
                    self.visit_stmt(body);
                }
                A::StmtKind::Switch { scrutinee, cases } => {
                    self.visit_expr(scrutinee);
                    for c in cases {
                        if let Some(v) = &c.value {
                            self.visit_expr(v);
                        }
                        self.walk_sorted(&c.body);
                    }
                }
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    self.visit_stmt(body);
                    for c in catches {
                        self.visit_stmt(&c.body);
                    }
                    if let Some(f) = finally {
                        self.visit_stmt(f);
                    }
                }
                A::StmtKind::With { target, body } => {
                    self.visit_expr(target);
                    self.visit_stmt(body);
                }
                A::StmtKind::Labeled { body, .. } => self.visit_stmt(body),
                A::StmtKind::Expr(e)
                | A::StmtKind::Return { expr: Some(e), .. }
                | A::StmtKind::Throw(e)
                | A::StmtKind::DefaultXmlNamespace(e) => self.visit_expr(e),
                A::StmtKind::SuperCall { args, .. } => {
                    for a in args {
                        self.visit_expr(a);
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

        fn visit_expr(&mut self, e: &'ast A::Expr) {
            match &e.kind {
                A::ExprKind::Ident(n) => {
                    if self.declared.contains(n) && !self.init.contains(n) {
                        self.out.insert(*n);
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
                A::ExprKind::Member { base, selector } => {
                    self.visit_expr(base);
                    match &selector.kind {
                        A::SelectorKind::Computed(x) => self.visit_expr(x),
                        A::SelectorKind::Filter(es) => {
                            for x in es {
                                self.visit_expr(x);
                            }
                        }
                        // The hand walk's Descendants arm was an empty
                        // stub (name-only check, no recursion).
                        A::SelectorKind::Descendants(_) | A::SelectorKind::NullCond(_) => {}
                        A::SelectorKind::Qualified(q) => {
                            if let Some(x) = &q.qualifier {
                                self.visit_expr(x);
                            }
                            if let Some(x) = &q.computed {
                                self.visit_expr(x);
                            }
                        }
                        A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => {}
                    }
                }
                A::ExprKind::Qualified(q) => {
                    if let Some(x) = &q.qualifier {
                        self.visit_expr(x);
                    }
                    if let Some(x) = &q.computed {
                        self.visit_expr(x);
                    }
                }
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
                | A::ExprKind::Coerce { expr: x, .. } => self.visit_expr(x),
                A::ExprKind::Xml { root, .. } => {
                    for x in root.holes() {
                        self.visit_expr(x);
                    }
                }
                A::ExprKind::Vector { items, .. } => {
                    for x in items {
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
                | A::ExprKind::Function(_)
                | A::ExprKind::Iterator(_) => {}
            }
        }
    }

    let mut scan = UseBeforeDeclScan {
        declared,
        init: params.iter().map(|p| p.name).collect(),
        out: HashSet::new(),
    };
    scan.walk_sorted(body);
    scan.out
}
