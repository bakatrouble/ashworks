//! Hoisted `var` slot collection.

use asc_parser::ast as A;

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

/// Collect function-scoped `var` slots in source order (first declaration
/// wins): `var` statements, `for` initializers and `for-in` bindings.
/// Nested function/class/interface bodies belong to their own functions
/// and are excluded.
#[allow(
    clippy::too_many_lines,
    reason = "exhaustive hoisted-var walk mirroring the reference scope collection"
)]
pub(in crate::emitter) fn collect_hoisted_vars(stmts: &[A::Stmt]) -> Vec<HoistedVar> {
    fn push_bindings(out: &mut Vec<HoistedVar>, bindings: &[A::VarBinding], force_default: bool) {
        for b in bindings {
            if let Some(h) = out.iter_mut().find(|h| h.name == b.name) {
                // A re-declaration of the same slot (`var d = 1; var d = 2;`,
                // or a repeated `for` initializer) forces the entry default
                // too: the reference re-marks the slot as needing init.
                h.force_default = true;
                continue;
            }
            out.push(HoistedVar {
                name: b.name.clone(),
                ty: b.ty.clone(),
                has_init: b.init.is_some(),
                force_default,
            });
        }
    }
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
    fn contains_branch(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Conditional { .. } => true,
            A::ExprKind::Binary { op, left, right } => {
                matches!(op, A::BinOp::And | A::BinOp::Or)
                    || contains_branch(left)
                    || contains_branch(right)
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                items.iter().any(contains_branch)
            }
            A::ExprKind::Object(fields) => fields.iter().any(|(_, v)| contains_branch(v)),
            A::ExprKind::Vector { items, .. } => items.iter().any(contains_branch),
            A::ExprKind::Member { base, selector } => {
                contains_branch(base)
                    || match &selector.kind {
                        A::SelectorKind::Computed(x) => contains_branch(x),
                        A::SelectorKind::Filter(es) => es.iter().any(contains_branch),
                        A::SelectorKind::Descendants(inner) => match &**inner {
                            A::SelectorKind::Computed(x) => contains_branch(x),
                            A::SelectorKind::Filter(es) => es.iter().any(contains_branch),
                            _ => false,
                        },
                        _ => false,
                    }
            }
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                contains_branch(callee) || args.iter().any(contains_branch)
            }
            A::ExprKind::Assign { target, value, .. } => {
                contains_branch(target) || contains_branch(value)
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => contains_branch(operand),
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => contains_branch(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => contains_branch(x),
            A::ExprKind::Xml { parts, .. } => parts
                .iter()
                .any(|p| matches!(p, A::XmlPart::Expr(x) if contains_branch(x))),
            _ => false,
        }
    }
    fn contains_filter_expr(e: &A::Expr) -> bool {
        match &e.kind {
            A::ExprKind::Member { base, selector } => {
                matches!(selector.kind, A::SelectorKind::Filter(_)) || contains_filter_expr(base)
            }
            A::ExprKind::Array(items) | A::ExprKind::Paren(items) => {
                items.iter().any(contains_filter_expr)
            }
            A::ExprKind::Object(fields) => fields.iter().any(|(_, v)| contains_filter_expr(v)),
            A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
                contains_filter_expr(callee) || args.iter().any(contains_filter_expr)
            }
            A::ExprKind::Assign { target, value, .. } => {
                contains_filter_expr(target) || contains_filter_expr(value)
            }
            A::ExprKind::Binary { left, right, .. } => {
                contains_filter_expr(left) || contains_filter_expr(right)
            }
            A::ExprKind::Unary { operand, .. }
            | A::ExprKind::Delete(operand)
            | A::ExprKind::Void(operand) => contains_filter_expr(operand),
            A::ExprKind::Conditional {
                cond,
                then_branch,
                else_branch,
            } => {
                contains_filter_expr(cond)
                    || contains_filter_expr(then_branch)
                    || contains_filter_expr(else_branch)
            }
            A::ExprKind::As { value, .. }
            | A::ExprKind::Is { value, .. }
            | A::ExprKind::InstanceOf { value, .. } => contains_filter_expr(value),
            A::ExprKind::Box(x)
            | A::ExprKind::ToObject(x)
            | A::ExprKind::Coerce { expr: x, .. } => contains_filter_expr(x),
            A::ExprKind::Xml { parts, .. } => parts
                .iter()
                .any(|p| matches!(p, A::XmlPart::Expr(x) if contains_filter_expr(x))),
            _ => false,
        }
    }
    fn walk(out: &mut Vec<HoistedVar>, s: &A::Stmt, in_flow: bool, leaked: &mut bool) {
        match &s.kind {
            A::StmtKind::Block(ss) => {
                for x in ss {
                    walk(out, x, in_flow, leaked);
                }
            }
            A::StmtKind::Var(v) => {
                push_bindings(out, &v.bindings, in_flow || *leaked);
                if v.bindings
                    .iter()
                    .filter_map(|b| b.init.as_ref())
                    .any(contains_branch)
                {
                    *leaked = false;
                }
            }
            A::StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                let mut inner = *leaked;
                walk(out, then_branch, true, &mut inner);
                if let Some(e) = else_branch {
                    walk(out, e, true, &mut inner);
                }
                *leaked = false;
            }
            A::StmtKind::While { body, .. } | A::StmtKind::DoWhile { body, .. } => {
                let mut inner = *leaked;
                walk(out, body, true, &mut inner);
                *leaked = false;
            }
            A::StmtKind::Labeled { body, .. } | A::StmtKind::With { body, .. } => {
                let mut inner = *leaked;
                walk(out, body, true, &mut inner);
            }
            A::StmtKind::For { init, body, .. } => {
                if let Some(A::ForInit::Var(v)) = init {
                    push_bindings(out, &v.bindings, in_flow || *leaked);
                }
                let mut inner = *leaked;
                walk(out, body, true, &mut inner);
                *leaked = false;
            }
            A::StmtKind::ForIn { binding, body, .. } => {
                if let A::ForInBinding::Var(v) = binding {
                    push_bindings(out, &v.bindings, in_flow || *leaked);
                }
                let mut inner = *leaked;
                walk(out, body, true, &mut inner);
                *leaked = true;
            }
            A::StmtKind::Switch { cases, .. } => {
                let mut inner = *leaked;
                for c in cases {
                    for x in &c.body {
                        walk(out, x, true, &mut inner);
                    }
                }
                *leaked = false;
            }
            A::StmtKind::Try {
                body,
                catches,
                finally,
            } => {
                let mut inner = *leaked;
                walk(out, body, true, &mut inner);
                for c in catches {
                    walk(out, &c.body, true, &mut inner);
                }
                if let Some(f) = finally {
                    walk(out, f, true, &mut inner);
                }
                *leaked = false;
            }
            A::StmtKind::Expr(e)
            | A::StmtKind::Return { expr: Some(e), .. }
            | A::StmtKind::Throw(e)
            | A::StmtKind::DefaultXmlNamespace(e) => {
                if contains_branch(e) {
                    *leaked = false;
                } else if contains_filter_expr(e) {
                    *leaked = true;
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<HoistedVar> = Vec::new();
    let mut leaked = false;
    for s in stmts {
        walk(&mut out, s, false, &mut leaked);
    }
    out
}
