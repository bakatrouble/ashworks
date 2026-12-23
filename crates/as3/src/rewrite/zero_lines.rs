//! Recursive span zeroing for synthesized members: the reference
//! `NodeFactory`-built AST sits at position 0
//! (`ActionBlockEmitter.setPosition` ignores `pos == 0`, so no
//! `DebugFile`/`DebugLine` ever flushes for such members and their
//! diagnostics remap to nothing). `tree::zero_synthetic_lines`
//! covered declaration roots; this walker extends the zeroing to
//! function bodies and nested expressions so the exemption holds
//! for every span the ABC emitter consults.

use ash_asc_parser::ast as A;
use ash_asc_parser::lexer::Span;

fn zero(span: &mut Span) {
    span.line = 0;
}

fn zero_expr(e: &mut A::Expr) {
    zero(&mut e.span);
    match &mut e.kind {
        A::ExprKind::Null
        | A::ExprKind::Bool(_)
        | A::ExprKind::Number(_)
        | A::ExprKind::Str(_)
        | A::ExprKind::Regex { .. }
        | A::ExprKind::Error(_)
        | A::ExprKind::Undefined
        | A::ExprKind::NaN
        | A::ExprKind::DecimalNaN
        | A::ExprKind::Decimal(_)
        | A::ExprKind::RawText(_)
        | A::ExprKind::Placeholder(_)
        | A::ExprKind::Ident(_)
        | A::ExprKind::This
        | A::ExprKind::Super => {}
        A::ExprKind::PseudoCall { args, .. } => {
            for arg in args {
                zero_expr(arg);
            }
        }
        A::ExprKind::Xml { root, .. } => {
            for inner in root.holes_mut() {
                zero_expr(inner);
            }
        }
        A::ExprKind::Vector { items, .. }
        | A::ExprKind::Array(items)
        | A::ExprKind::Paren(items) => {
            for item in items {
                zero_expr(item);
            }
        }
        A::ExprKind::Box(inner)
        | A::ExprKind::ToObject(inner)
        | A::ExprKind::Delete(inner)
        | A::ExprKind::Void(inner) => {
            zero_expr(inner);
        }
        A::ExprKind::Coerce { expr, .. } => zero_expr(expr),
        A::ExprKind::Iterator(it) => {
            zero_expr(&mut it.object);
            zero_expr(&mut it.index);
        }
        A::ExprKind::Object(fields) => {
            for (_, value) in fields {
                zero_expr(value);
            }
        }
        A::ExprKind::Function(f) => zero_function(f),
        A::ExprKind::Member { base, selector } => {
            zero_expr(base);
            zero_selector(selector);
        }
        A::ExprKind::Qualified(q) => zero_qualified(q),
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            zero_expr(callee);
            for arg in args {
                zero_expr(arg);
            }
        }
        A::ExprKind::Assign { target, value, .. } => {
            zero_expr(target);
            zero_expr(value);
        }
        A::ExprKind::Binary { left, right, .. } => {
            zero_expr(left);
            zero_expr(right);
        }
        A::ExprKind::Unary { operand, .. } => zero_expr(operand),
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            zero_expr(cond);
            zero_expr(then_branch);
            zero_expr(else_branch);
        }
        A::ExprKind::As { value, .. }
        | A::ExprKind::Is { value, .. }
        | A::ExprKind::InstanceOf { value, .. } => zero_expr(value),
    }
}

fn zero_qualified(q: &mut A::Qualified) {
    if let Some(qualifier) = &mut q.qualifier {
        zero_expr(qualifier);
    }
    if let Some(computed) = &mut q.computed {
        zero_expr(computed);
    }
}

fn zero_selector(selector: &mut A::Selector) {
    zero(&mut selector.span);
    match &mut selector.kind {
        A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => {}
        A::SelectorKind::Computed(inner) => zero_expr(inner),
        A::SelectorKind::Qualified(q) => zero_qualified(q),
        A::SelectorKind::NullCond(inner) => {
            // `?.sel`: zero the guarded step like descendants.
            match inner.as_mut() {
                A::SelectorKind::Computed(e) => zero_expr(e),
                A::SelectorKind::Filter(items) => {
                    for item in items {
                        zero_expr(item);
                    }
                }
                A::SelectorKind::Qualified(q) => zero_qualified(q),
                A::SelectorKind::Descendants(_)
                | A::SelectorKind::NullCond(_)
                | A::SelectorKind::Name(_)
                | A::SelectorKind::ApplyType(_) => {}
            }
        }
        A::SelectorKind::Descendants(inner) => {
            // `..sel`: wrap a throwaway selector view over the kind.
            match inner.as_mut() {
                A::SelectorKind::Computed(e) => zero_expr(e),
                A::SelectorKind::Filter(items) => {
                    for item in items {
                        zero_expr(item);
                    }
                }
                A::SelectorKind::Qualified(q) => zero_qualified(q),
                A::SelectorKind::Descendants(_)
                | A::SelectorKind::NullCond(_)
                | A::SelectorKind::Name(_)
                | A::SelectorKind::ApplyType(_) => {}
            }
        }
        A::SelectorKind::Filter(items) => {
            for item in items {
                zero_expr(item);
            }
        }
    }
}

fn zero_var(v: &mut A::VarDef) {
    zero(&mut v.span);
    for binding in &mut v.bindings {
        zero(&mut binding.span);
        if let Some(init) = &mut binding.init {
            zero_expr(init);
        }
    }
}

fn zero_function(f: &mut A::FunctionDef) {
    zero(&mut f.span);
    if let Some(span) = &mut f.name_span {
        zero(span);
    }
    if let Some(span) = &mut f.close_span {
        zero(span);
    }
    for param in &mut f.sig.params {
        zero(&mut param.span);
    }
    if let Some(body) = &mut f.body {
        for stmt in body {
            zero_stmt(stmt);
        }
    }
}

/// Zero every span in one statement (recursive over nested
/// statements and expressions).
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one arm per Stmt variant mirroring stmt_line's span sources; splitting would scatter the variant table"
)]
pub(crate) fn zero_stmt(stmt: &mut A::Stmt) {
    match &mut stmt.kind {
        A::StmtKind::Block(stmts) => {
            for s in stmts {
                zero_stmt(s);
            }
        }
        A::StmtKind::Empty
        | A::StmtKind::Import(_)
        | A::StmtKind::Include(_)
        | A::StmtKind::BinaryDef(_)
        | A::StmtKind::UsePragma(_)
        | A::StmtKind::Class(_)
        | A::StmtKind::Interface(_)
        | A::StmtKind::RawText(_)
        | A::StmtKind::Placeholder(_)
        | A::StmtKind::Comment(_)
        | A::StmtKind::Error(_) => {}
        A::StmtKind::Expr(e) | A::StmtKind::Throw(e) | A::StmtKind::DefaultXmlNamespace(e) => {
            zero_expr(e);
        }
        A::StmtKind::Var(v) => zero_var(v),
        A::StmtKind::Function(f) => zero_function(f),
        A::StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            zero_expr(cond);
            zero_stmt(then_branch);
            if let Some(else_branch) = else_branch {
                zero_stmt(else_branch);
            }
        }
        A::StmtKind::While { cond, body } => {
            zero_expr(cond);
            zero_stmt(body);
        }
        A::StmtKind::DoWhile { body, cond } => {
            zero_stmt(body);
            zero_expr(cond);
        }
        A::StmtKind::For {
            init,
            cond,
            step,
            body,
        } => {
            match init {
                Some(A::ForInit::Var(v)) => zero_var(v),
                Some(A::ForInit::Expr(e)) => zero_expr(e),
                None => {}
            }
            if let Some(cond) = cond {
                zero_expr(cond);
            }
            if let Some(step) = step {
                zero_expr(step);
            }
            zero_stmt(body);
        }
        A::StmtKind::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            match binding {
                A::ForInBinding::Var(v) => zero_var(v),
                A::ForInBinding::Expr(e) => zero_expr(e),
            }
            zero_expr(target);
            zero_stmt(body);
        }
        A::StmtKind::Switch { scrutinee, cases } => {
            zero_expr(scrutinee);
            for case in cases {
                if let Some(value) = &mut case.value {
                    zero_expr(value);
                }
                for s in &mut case.body {
                    zero_stmt(s);
                }
            }
        }
        A::StmtKind::Try {
            body,
            catches,
            finally,
        } => {
            zero_stmt(body);
            for catch in catches {
                zero(&mut catch.param.span);
                zero_stmt(&mut catch.body);
            }
            if let Some(finally) = finally {
                zero_stmt(finally);
            }
        }
        A::StmtKind::Return { expr, span } => {
            zero(span);
            if let Some(expr) = expr {
                zero_expr(expr);
            }
        }
        A::StmtKind::Break { span, .. }
        | A::StmtKind::Continue { span, .. }
        | A::StmtKind::UseNamespace { span, .. } => zero(span),
        A::StmtKind::Labeled { body, .. } => zero_stmt(body),
        A::StmtKind::SuperCall { args, span } => {
            zero(span);
            for arg in args {
                zero_expr(arg);
            }
        }
        A::StmtKind::With { target, body } => {
            zero_expr(target);
            zero_stmt(body);
        }
        A::StmtKind::NamespaceDef {
            name_span,
            value,
            span,
            ..
        } => {
            zero(span);
            if let Some(name_span) = name_span {
                zero(name_span);
            }
            if let Some(value) = value {
                zero_expr(value);
            }
        }
    }
}
