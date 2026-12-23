//! Filter-flip entry defaults (probe-pinned): the first E4X filter
//! expression flips the function's default mode. Vars declared at
//! flip depth or deeper afterwards get entry defaults; when the flip
//! is a var initializer, vars declared before it get them
//! retroactively — unless a ternary in a later var initializer
//! cancels the retroactive set (a later filter initializer re-arms
//! it), and a ternary seen before the flip suppresses retroactive
//! defaults for vars declared after it. Nested function bodies are
//! excluded. The flip's own result variable is not defaulted by this
//! scan (see `filter_default_names` for its separate rule).

use ash_asc_parser::Symbol;
use ash_asc_parser::ast as A;
use ash_asc_parser::visit::Visit;
use std::collections::HashSet;

use super::flags_probe::expr_flags;

/// Flip-state visitor (former hand `walk_stmt`/`scan_expr`/
/// `process_binding` recursion): the walk depth becomes
/// a field incremented across block/switch boundaries as before.
struct Flip {
    pre_candidates: Vec<Symbol>,
    retroactive: HashSet<Symbol>,
    post: HashSet<Symbol>,
    depth: Option<usize>,
    /// Stop adding retroactive candidates: a ternary before the
    /// flip, or an activating `try` before the flip, closes the
    /// candidate set to vars declared before it.
    pre_closed: bool,
    /// Flip came from a non-initializer filter: only the next
    /// declared var defaults.
    mini_mode: bool,
    mini_next: bool,
    walk_depth: usize,
}

impl Flip {
    fn scan_expr(&mut self, e: &A::Expr) {
        let (has_filter, has_ternary) = expr_flags(e);
        if has_filter {
            if self.depth.is_none() {
                self.depth = Some(self.walk_depth);
                self.mini_mode = true;
            }
            if self.mini_mode {
                self.mini_next = true;
            }
        }
        if has_ternary && self.depth.is_none() {
            self.pre_closed = true;
        }
    }

    fn process_binding(&mut self, name: Symbol, init: Option<&A::Expr>) {
        let (has_filter, has_ternary) = init.map_or((false, false), expr_flags);
        if has_filter {
            let was_flipped = self.depth.is_some();
            if !was_flipped {
                self.depth = Some(self.walk_depth);
            }
            self.mini_mode = false;
            self.mini_next = false;
            // (Re-)arm retroactive defaults for pre-flip declarations.
            self.retroactive = self.pre_candidates.iter().copied().collect();
            if was_flipped && self.walk_depth >= self.depth.unwrap_or(0) {
                self.post.insert(name);
            }
            return;
        }
        if self.mini_mode {
            if self.mini_next {
                self.post.insert(name);
                self.mini_next = false;
            }
            return;
        }
        if self.depth.is_some() {
            if self.walk_depth >= self.depth.unwrap_or(0) {
                self.post.insert(name);
            }
            // A ternary in a post-flip initializer cancels the
            // retroactive set (post-flip vars keep their defaults).
            if has_ternary {
                self.retroactive.clear();
            }
            return;
        }
        if has_ternary {
            self.pre_closed = true;
            return;
        }
        if !self.pre_closed {
            self.pre_candidates.push(name);
        }
    }
}

impl<'ast> Visit<'ast> for Flip {
    #[expect(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "exhaustive statement walk mirroring the reference AST"
    )]
    fn visit_stmt(&mut self, s: &'ast A::Stmt) {
        match &s.kind {
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    self.process_binding(b.name, b.init.as_ref());
                }
            }
            A::StmtKind::Block(ss) => {
                self.walk_depth += 1;
                for x in ss {
                    self.visit_stmt(x);
                }
                self.walk_depth -= 1;
            }
            A::StmtKind::Expr(e)
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::NamespaceDef { value: Some(e), .. } => {
                self.scan_expr(e);
            }
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    self.scan_expr(a);
                }
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.scan_expr(cond);
                self.visit_stmt(then_branch);
                if let Some(e) = else_branch {
                    self.visit_stmt(e);
                }
            }
            A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { cond, body } => {
                self.scan_expr(cond);
                self.visit_stmt(body);
            }
            A::StmtKind::For {
                init,
                cond,
                step,
                body,
            } => {
                match init {
                    Some(A::ForInit::Var(v)) => {
                        for b in &v.bindings {
                            self.process_binding(b.name, b.init.as_ref());
                        }
                    }
                    Some(A::ForInit::Expr(e)) => self.scan_expr(e),
                    None => {}
                }
                if let Some(c) = cond {
                    self.scan_expr(c);
                }
                if let Some(x) = step {
                    self.scan_expr(x);
                }
                self.visit_stmt(body);
            }
            A::StmtKind::ForIn {
                binding,
                target,
                body,
                ..
            } => {
                match binding {
                    A::ForInBinding::Var(v) => {
                        for b in &v.bindings {
                            self.process_binding(b.name, b.init.as_ref());
                        }
                    }
                    A::ForInBinding::Expr(e) => self.scan_expr(e),
                }
                self.scan_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                self.scan_expr(scrutinee);
                for c in cases {
                    if let Some(v) = &c.value {
                        self.walk_depth += 1;
                        self.scan_expr(v);
                        self.walk_depth -= 1;
                    }
                    self.walk_depth += 1;
                    for x in &c.body {
                        self.visit_stmt(x);
                    }
                    self.walk_depth -= 1;
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                if self.depth.is_none()
                    && (finally.is_some() || catches.iter().any(|c| !stmt_is_empty(&c.body)))
                {
                    self.pre_closed = true;
                }
                self.visit_stmt(body);
                for c in catches {
                    self.visit_stmt(&c.body);
                }
                if let Some(f) = finally {
                    self.visit_stmt(f);
                }
            }
            A::StmtKind::With { target, body } => {
                self.scan_expr(target);
                self.visit_stmt(body);
            }
            A::StmtKind::Labeled { body, .. } => self.visit_stmt(body),
            A::StmtKind::Empty
            | A::StmtKind::Function(_)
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
}

fn stmt_is_empty(s: &A::Stmt) -> bool {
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

pub(in super::super) fn flip_default_names(
    body: &[A::Stmt],
    declared: &HashSet<Symbol>,
) -> HashSet<Symbol> {
    let mut st = Flip {
        pre_candidates: Vec::new(),
        retroactive: HashSet::new(),
        post: HashSet::new(),
        depth: None,
        pre_closed: false,
        mini_mode: false,
        mini_next: false,
        walk_depth: 0,
    };
    for s in body {
        st.visit_stmt(s);
    }
    let mut out: HashSet<Symbol> = st.post;
    out.extend(st.retroactive);
    out.retain(|n| declared.contains(n));
    out
}
