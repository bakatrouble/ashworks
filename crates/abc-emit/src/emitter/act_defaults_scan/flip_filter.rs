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

use asc_parser::ast as A;
use std::collections::HashSet;

#[allow(
    clippy::too_many_lines,
    reason = "document-order walk mirroring the reference codegen order"
)]
pub(in super::super) fn flip_default_names(
    body: &[A::Stmt],
    declared: &HashSet<String>,
) -> HashSet<String> {
    /// `(has_filter, has_ternary)` for an expression, nested function
    /// bodies excluded.
    fn expr_flags(e: &A::Expr) -> (bool, bool) {
        fn sel_filter(k: &A::SelectorKind) -> bool {
            match k {
                A::SelectorKind::Filter(_) => true,
                A::SelectorKind::Descendants(inner) => sel_filter(inner),
                A::SelectorKind::Computed(x) => expr_flags(x).0,
                _ => false,
            }
        }
        match &e.kind {
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                let a = expr_flags(cond);
                let b = expr_flags(then_branch);
                let c = expr_flags(else_branch);
                (a.0 || b.0 || c.0, true)
            }
            A::ExprKind::Member { base, selector } => {
                let b = expr_flags(base);
                (b.0 || sel_filter(&selector.kind), b.1)
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                fold(items.iter().map(expr_flags))
            }
            A::ExprKind::Vector { items, .. } => fold(items.iter().map(expr_flags)),
            A::ExprKind::Object(fields) => fold(fields.iter().map(|(_, v)| expr_flags(v))),
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                let c = expr_flags(callee);
                let a = fold(args.iter().map(expr_flags));
                (c.0 || a.0, c.1 || a.1)
            }
            A::ExprKind::Assign { target, value, .. } => {
                let t = expr_flags(target);
                let v = expr_flags(value);
                (t.0 || v.0, t.1 || v.1)
            }
            A::ExprKind::Binary { left, right, .. } => {
                let l = expr_flags(left);
                let r = expr_flags(right);
                (l.0 || r.0, l.1 || r.1)
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => expr_flags(operand),
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => expr_flags(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => expr_flags(x),
            A::ExprKind::Xml { parts, .. } => fold(parts.iter().filter_map(|p| match p {
                A::XmlPart::Expr(x) => Some(expr_flags(x)),
                A::XmlPart::Text(_) => None,
            })),
            A::ExprKind::Qualified(q) => {
                let a = q.qualifier.as_deref().map_or((false, false), expr_flags);
                let b = q.computed.as_deref().map_or((false, false), expr_flags);
                (a.0 || b.0, a.1 || b.1)
            }
            _ => (false, false),
        }
    }
    fn fold(it: impl Iterator<Item = (bool, bool)>) -> (bool, bool) {
        it.fold((false, false), |acc, x| (acc.0 || x.0, acc.1 || x.1))
    }

    struct Flip {
        pre_candidates: Vec<String>,
        retroactive: HashSet<String>,
        post: HashSet<String>,
        depth: Option<usize>,
        /// Stop adding retroactive candidates: a ternary before the
        /// flip, or an activating `try` before the flip, closes the
        /// candidate set to vars declared before it.
        pre_closed: bool,
        /// Flip came from a non-initializer filter: only the next
        /// declared var defaults.
        mini_mode: bool,
        mini_next: bool,
    }

    fn stmt_is_empty(s: &A::Stmt) -> bool {
        match &s.kind {
            A::StmtKind::Block(ss) => ss.iter().all(stmt_is_empty),
            _ => false,
        }
    }

    fn scan_expr(e: &A::Expr, depth: usize, st: &mut Flip) {
        let (has_filter, has_ternary) = expr_flags(e);
        if has_filter {
            if st.depth.is_none() {
                st.depth = Some(depth);
                st.mini_mode = true;
            }
            if st.mini_mode {
                st.mini_next = true;
            }
        }
        if has_ternary && st.depth.is_none() {
            st.pre_closed = true;
        }
    }

    fn process_binding(name: &str, init: Option<&A::Expr>, depth: usize, st: &mut Flip) {
        let (has_filter, has_ternary) = init.map_or((false, false), expr_flags);
        if has_filter {
            let was_flipped = st.depth.is_some();
            if !was_flipped {
                st.depth = Some(depth);
            }
            st.mini_mode = false;
            st.mini_next = false;
            // (Re-)arm retroactive defaults for pre-flip declarations.
            st.retroactive = st.pre_candidates.iter().cloned().collect();
            if was_flipped && depth >= st.depth.unwrap_or(0) {
                st.post.insert(name.to_string());
            }
            return;
        }
        if st.mini_mode {
            if st.mini_next {
                st.post.insert(name.to_string());
                st.mini_next = false;
            }
            return;
        }
        if st.depth.is_some() {
            if depth >= st.depth.unwrap_or(0) {
                st.post.insert(name.to_string());
            }
            // A ternary in a post-flip initializer cancels the
            // retroactive set (post-flip vars keep their defaults).
            if has_ternary {
                st.retroactive.clear();
            }
            return;
        }
        if has_ternary {
            st.pre_closed = true;
            return;
        }
        if !st.pre_closed {
            st.pre_candidates.push(name.to_string());
        }
    }

    fn walk_stmts(stmts: &[A::Stmt], depth: usize, st: &mut Flip) {
        for s in stmts {
            walk_stmt(s, depth, st);
        }
    }

    #[allow(
        clippy::cognitive_complexity,
        reason = "exhaustive statement walk mirroring the reference AST"
    )]
    fn walk_stmt(s: &A::Stmt, depth: usize, st: &mut Flip) {
        match &s.kind {
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    process_binding(&b.name, b.init.as_ref(), depth, st);
                }
            }
            A::StmtKind::Block(ss) => walk_stmts(ss, depth + 1, st),
            A::StmtKind::Expr(e)
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::NamespaceDef { value: Some(e), .. } => {
                scan_expr(e, depth, st);
            }
            A::StmtKind::SuperCall { args, .. } => {
                for a in args {
                    scan_expr(a, depth, st);
                }
            }
            A::StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                scan_expr(cond, depth, st);
                walk_stmt(then_branch, depth, st);
                if let Some(e) = else_branch {
                    walk_stmt(e, depth, st);
                }
            }
            A::StmtKind::While { cond, body } | A::StmtKind::DoWhile { cond, body } => {
                scan_expr(cond, depth, st);
                walk_stmt(body, depth, st);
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
                            process_binding(&b.name, b.init.as_ref(), depth, st);
                        }
                    }
                    Some(A::ForInit::Expr(e)) => scan_expr(e, depth, st),
                    None => {}
                }
                if let Some(c) = cond {
                    scan_expr(c, depth, st);
                }
                if let Some(x) = step {
                    scan_expr(x, depth, st);
                }
                walk_stmt(body, depth, st);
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
                            process_binding(&b.name, b.init.as_ref(), depth, st);
                        }
                    }
                    A::ForInBinding::Expr(e) => scan_expr(e, depth, st),
                }
                scan_expr(target, depth, st);
                walk_stmt(body, depth, st);
            }
            A::StmtKind::Switch { scrutinee, cases } => {
                scan_expr(scrutinee, depth, st);
                for c in cases {
                    if let Some(v) = &c.value {
                        scan_expr(v, depth + 1, st);
                    }
                    walk_stmts(&c.body, depth + 1, st);
                }
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                if st.depth.is_none()
                    && (finally.is_some() || catches.iter().any(|c| !stmt_is_empty(&c.body)))
                {
                    st.pre_closed = true;
                }
                walk_stmt(body, depth, st);
                for c in catches {
                    walk_stmt(&c.body, depth, st);
                }
                if let Some(f) = finally {
                    walk_stmt(f, depth, st);
                }
            }
            A::StmtKind::With { target, body } => {
                scan_expr(target, depth, st);
                walk_stmt(body, depth, st);
            }
            A::StmtKind::Labeled { body, .. } => walk_stmt(body, depth, st),
            _ => {}
        }
    }

    let mut st = Flip {
        pre_candidates: Vec::new(),
        retroactive: HashSet::new(),
        post: HashSet::new(),
        depth: None,
        pre_closed: false,
        mini_mode: false,
        mini_next: false,
    };
    walk_stmts(body, 0, &mut st);
    let mut out: HashSet<String> = st.post;
    out.extend(st.retroactive);
    out.retain(|n| declared.contains(n));
    out
}
