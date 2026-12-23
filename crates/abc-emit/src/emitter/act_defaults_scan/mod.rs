//! Entry-default name scans: `try`-touched and filter-touched vars.

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;
use std::collections::HashSet;

mod filter;
mod flags_probe;
mod flip_filter;
mod idents;
mod probes;
mod use_before_decl;

pub(super) use filter::filter_default_names;
pub(super) use flip_filter::flip_default_names;
pub(super) use use_before_decl::use_before_decl_names;

/// Declared vars referenced inside any `try`/`catch`/`finally` of this
/// function (nested function bodies excluded).
///
/// Formerly the hand `refs_stmts`/`refs_expr`/`refs_headers` recursion
/// with a `collect` flag and a fresh accumulator per `try` region;
/// now a `Visit`: `collect` is a field flipped inside
/// try regions, and the per-region accumulators are a stack (each
/// region's set merges declared-filtered into its parent on exit,
/// exactly as the hand walk extended the caller's `out`).
#[expect(
    clippy::too_many_lines,
    reason = "exhaustive statement walk mirroring the reference AST"
)]
pub(super) fn try_default_names(body: &[A::Stmt], declared: &HashSet<Symbol>) -> HashSet<Symbol> {
    struct TryRefsScan<'a> {
        declared: &'a HashSet<Symbol>,
        out: HashSet<Symbol>,
        collect: bool,
        found_stack: Vec<HashSet<Symbol>>,
    }

    impl TryRefsScan<'_> {
        fn record(&mut self, name: &str) {
            if let Some(top) = self.found_stack.last_mut() {
                top.insert(Symbol::intern(name));
            } else {
                self.out.insert(Symbol::intern(name));
            }
        }

        /// Header/case expressions of `for`/`for-in`/`switch` statements
        /// (only reached when collecting, i.e. inside a try region).
        fn refs_headers(&mut self, s: &A::Stmt) {
            match &s.kind {
                A::StmtKind::For {
                    init, cond, step, ..
                } => {
                    if let Some(A::ForInit::Var(v)) = init {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                self.visit_expr(e);
                            }
                        }
                    }
                    if let Some(A::ForInit::Expr(e)) = init {
                        self.visit_expr(e);
                    }
                    if let Some(c) = cond {
                        self.visit_expr(c);
                    }
                    if let Some(s) = step {
                        self.visit_expr(s);
                    }
                }
                A::StmtKind::ForIn {
                    binding, target, ..
                } => {
                    match binding {
                        A::ForInBinding::Var(v) => {
                            for b in &v.bindings {
                                if let Some(e) = &b.init {
                                    self.visit_expr(e);
                                }
                            }
                        }
                        A::ForInBinding::Expr(e) => self.visit_expr(e),
                    }
                    self.visit_expr(target);
                }
                A::StmtKind::Switch { scrutinee, cases } => {
                    self.visit_expr(scrutinee);
                    for c in cases {
                        if let Some(v) = &c.value {
                            self.visit_expr(v);
                        }
                        let saved_collect = self.collect;
                        self.collect = true;
                        for x in &c.body {
                            self.visit_stmt(x);
                        }
                        self.collect = saved_collect;
                    }
                }
                _ => {}
            }
        }
    }

    impl<'ast> Visit<'ast> for TryRefsScan<'_> {
        fn visit_stmt(&mut self, s: &'ast A::Stmt) {
            match &s.kind {
                A::StmtKind::Try {
                    body,
                    catches,
                    finally,
                } => {
                    let mut found = HashSet::new();
                    self.found_stack.push(std::mem::take(&mut found));
                    let saved_collect = self.collect;
                    self.collect = true;
                    self.visit_stmt(body);
                    for c in catches {
                        self.visit_stmt(&c.body);
                    }
                    if let Some(f) = finally {
                        self.visit_stmt(f);
                    }
                    self.collect = saved_collect;
                    let found = self.found_stack.pop().unwrap_or_default();
                    let declared = self.declared;
                    let filtered: HashSet<Symbol> =
                        found.into_iter().filter(|n| declared.contains(n)).collect();
                    if let Some(top) = self.found_stack.last_mut() {
                        top.extend(filtered);
                    } else {
                        self.out.extend(filtered);
                    }
                }
                A::StmtKind::Block(ss) => {
                    for x in ss {
                        self.visit_stmt(x);
                    }
                }
                A::StmtKind::Var(v) => {
                    if self.collect {
                        for b in &v.bindings {
                            if let Some(e) = &b.init {
                                self.visit_expr(e);
                            }
                        }
                    }
                }
                A::StmtKind::Expr(e)
                | A::StmtKind::Return { expr: Some(e), .. }
                | A::StmtKind::Throw(e) => {
                    if self.collect {
                        self.visit_expr(e);
                    }
                }
                A::StmtKind::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.visit_stmt(then_branch);
                    if let Some(e) = else_branch {
                        self.visit_stmt(e);
                    }
                }
                A::StmtKind::While { body, .. }
                | A::StmtKind::DoWhile { body, .. }
                | A::StmtKind::With { body, .. }
                | A::StmtKind::Labeled { body, .. } => {
                    self.visit_stmt(body);
                }
                A::StmtKind::For { body, .. } | A::StmtKind::ForIn { body, .. } => {
                    if self.collect {
                        self.refs_headers(s);
                    }
                    self.visit_stmt(body);
                }
                A::StmtKind::Switch { .. } => {
                    if self.collect {
                        self.refs_headers(s);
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
                | A::StmtKind::DefaultXmlNamespace(_)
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
                    self.record(n);
                }
                A::ExprKind::Array(items)
                | A::ExprKind::Paren(items)
                | A::ExprKind::Vector { items, .. } => {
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
                        A::SelectorKind::Name(_)
                        | A::SelectorKind::Qualified(_)
                        | A::SelectorKind::Descendants(_)
                        | A::SelectorKind::NullCond(_)
                        | A::SelectorKind::ApplyType(_) => {}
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
                A::ExprKind::Assign { op, target, value } => {
                    // A plain `=` to a bare identifier is a write, not a
                    // read: the reference does not default a var only
                    // written inside `try` (probe-verified). Compound
                    // ops and member/computed targets still read.
                    if *op != A::AssignOp::Eq || !matches!(target.kind, A::ExprKind::Ident(_)) {
                        self.visit_expr(target);
                    }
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
                A::ExprKind::Qualified(q) => {
                    if let Some(x) = &q.qualifier {
                        self.visit_expr(x);
                    }
                    if let Some(k) = &q.computed {
                        self.visit_expr(k);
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
                | A::ExprKind::Object(_)
                | A::ExprKind::Iterator(_) => {}
            }
        }
    }

    let mut scan = TryRefsScan {
        declared,
        out: HashSet::new(),
        collect: false,
        found_stack: Vec::new(),
    };
    for s in body {
        scan.visit_stmt(s);
    }
    scan.out
}
