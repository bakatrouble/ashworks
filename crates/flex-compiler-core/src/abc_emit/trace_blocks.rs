//! Binding scan for authored omit-trace stripping (see
//! [`super::trace_omit`]): whether a subtree contains a
//! `trace` binding or write that could make a bare
//! `trace(...)` call resolve to something other than the
//! global builtin.

use asc_frontend::ast as A;

pub(crate) fn is_trace_ident(expr: &A::Expr) -> bool {
    matches!(&expr.kind, A::ExprKind::Ident(name) if name == "trace")
}

/// `import a.trace` binds the bare name; `import a.*` may.
pub(crate) fn import_blocks(path: &str) -> bool {
    matches!(path.rsplit('.').next(), Some("trace" | "*"))
}

/// Class-wide disable: a blocking import, a top-level
/// statement binding, or a generated-class trait named
/// `trace` (script function/var, instance slot, or the
/// class name itself via its constructor).
pub(crate) fn class_level_blocks(program: &A::Program) -> bool {
    if program.statements.iter().any(stmt_blocks) {
        return true;
    }
    for package in &program.packages {
        for item in &package.items {
            let blocked = match item {
                A::PackageItem::Import(import) => import_blocks(&import.path),
                A::PackageItem::Stmt(stmt) => match stmt.as_ref() {
                    A::Stmt::Class(class) => class.members.iter().any(member_blocks),
                    other => stmt_blocks(other),
                },
            };
            if blocked {
                return true;
            }
        }
    }
    false
}

fn member_blocks(stmt: &A::Stmt) -> bool {
    match stmt {
        A::Stmt::Function(f) => f.name.as_deref() == Some("trace"),
        A::Stmt::Var(v) => v.bindings.iter().any(|b| b.name == "trace"),
        other => stmt_blocks(other),
    }
}

fn var_blocks(var: &A::VarDef) -> bool {
    var.bindings
        .iter()
        .any(|binding| binding.name == "trace" || binding.init.as_ref().is_some_and(expr_blocks))
}

pub(crate) fn function_blocks(function: &A::FunctionDef) -> bool {
    function.name.as_deref() == Some("trace")
        || function
            .sig
            .params
            .iter()
            .any(|param| param.name == "trace" || param.default.as_ref().is_some_and(expr_blocks))
        || function
            .body
            .as_ref()
            .is_some_and(|body| body.iter().any(stmt_blocks))
}

/// Whether a statement subtree contains anything that could
/// make a bare `trace` inside it resolve to something
/// other than the global builtin.
fn stmt_blocks(stmt: &A::Stmt) -> bool {
    match stmt {
        A::Stmt::Block(stmts) => stmts.iter().any(stmt_blocks),
        A::Stmt::Var(var) => var_blocks(var),
        A::Stmt::Function(function) => function_blocks(function),
        // Any nested type definition: bare names inside its
        // members may resolve to its own or inherited traits.
        // `include` likewise: its nodes reach timeline
        // generation unexpanded (the raw parser keeps
        // `Stmt::Include`; only the ASC adapter splice-
        // expands upstream, never on this path), and an
        // included file could bind `trace` in the source.
        A::Stmt::Class(_) | A::Stmt::Interface(_) | A::Stmt::Include(_) => true,
        A::Stmt::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_blocks(cond)
                || stmt_blocks(then_branch)
                || else_branch.as_ref().is_some_and(|b| stmt_blocks(b))
        }
        A::Stmt::While { cond, body } | A::Stmt::DoWhile { cond, body } => {
            expr_blocks(cond) || stmt_blocks(body)
        }
        A::Stmt::For {
            init,
            cond,
            step,
            body,
        } => {
            let init_blocks = match init {
                Some(A::ForInit::Var(var)) => var_blocks(var),
                Some(A::ForInit::Expr(e)) => expr_blocks(e),
                None => false,
            };
            init_blocks
                || cond.as_ref().is_some_and(expr_blocks)
                || step.as_ref().is_some_and(expr_blocks)
                || stmt_blocks(body)
        }
        A::Stmt::ForIn {
            binding,
            target,
            body,
            ..
        } => {
            let binding_blocks = match binding {
                A::ForInBinding::Var(var) => var_blocks(var),
                A::ForInBinding::Expr(e) => is_trace_ident(e) || expr_blocks(e),
            };
            binding_blocks || expr_blocks(target) || stmt_blocks(body)
        }
        A::Stmt::Switch { scrutinee, cases } => {
            expr_blocks(scrutinee)
                || cases.iter().any(|case| {
                    case.value.as_ref().is_some_and(expr_blocks)
                        || case.body.iter().any(stmt_blocks)
                })
        }
        A::Stmt::Try {
            body,
            catches,
            finally,
        } => {
            stmt_blocks(body)
                || catches.iter().any(|catch| {
                    catch.param.name == "trace"
                        || catch.param.default.as_ref().is_some_and(expr_blocks)
                        || stmt_blocks(&catch.body)
                })
                || finally.as_ref().is_some_and(|b| stmt_blocks(b))
        }
        A::Stmt::Return { expr, .. } => expr.as_ref().is_some_and(expr_blocks),
        A::Stmt::Expr(e) | A::Stmt::Throw(e) | A::Stmt::DefaultXmlNamespace(e) => expr_blocks(e),
        A::Stmt::Labeled { body, .. } => stmt_blocks(body),
        A::Stmt::Import(import) => import_blocks(&import.path),
        A::Stmt::Empty
        | A::Stmt::Break { .. }
        | A::Stmt::Continue { .. }
        | A::Stmt::UseNamespace { .. }
        | A::Stmt::UsePragma(_)
        | A::Stmt::Error(_) => false,
        A::Stmt::SuperCall { args, .. } => args.iter().any(expr_blocks),
        A::Stmt::With { target, body } => expr_blocks(target) || stmt_blocks(body),
        A::Stmt::NamespaceDef { name, value, .. } => {
            name == "trace" || value.as_ref().is_some_and(expr_blocks)
        }
        A::Stmt::BinaryDef(def) => match def {
            A::BinaryDef::Program => false,
            A::BinaryDef::ClassDef { name } | A::BinaryDef::InterfaceDef { name } => {
                name == "trace"
            }
            A::BinaryDef::FunctionDef { name } => name.as_deref() == Some("trace"),
        },
    }
}

fn selector_blocks(selector: &A::SelectorKind) -> bool {
    match selector {
        A::SelectorKind::Computed(e) => expr_blocks(e),
        A::SelectorKind::Qualified(q) => qualified_blocks(q),
        A::SelectorKind::Descendants(inner) => selector_blocks(inner),
        A::SelectorKind::Filter(conds) => conds.iter().any(expr_blocks),
        A::SelectorKind::Name(_) | A::SelectorKind::ApplyType(_) => false,
    }
}

fn qualified_blocks(qualified: &A::Qualified) -> bool {
    qualified.qualifier.as_ref().is_some_and(|q| expr_blocks(q))
        || qualified.computed.as_ref().is_some_and(|c| expr_blocks(c))
}

/// Whether an expression subtree contains a `trace`
/// binding, a write to `trace`, or a nested function/type
/// that does. A bare read of `trace` (including a call in
/// value position, which is preserved as-is) does not block.
fn expr_blocks(expr: &A::Expr) -> bool {
    match &expr.kind {
        A::ExprKind::Null
        | A::ExprKind::Bool(_)
        | A::ExprKind::Number(_)
        | A::ExprKind::Str(_)
        | A::ExprKind::Regex { .. }
        | A::ExprKind::Error(_)
        | A::ExprKind::Ident(_)
        | A::ExprKind::This
        | A::ExprKind::Super => false,
        A::ExprKind::Xml { parts, .. } => parts.iter().any(|part| match part {
            A::XmlPart::Text(_) => false,
            A::XmlPart::Expr(e) => expr_blocks(e),
        }),
        A::ExprKind::Vector { items, .. } | A::ExprKind::Array(items) => {
            items.iter().any(expr_blocks)
        }
        A::ExprKind::Box(inner) | A::ExprKind::ToObject(inner) | A::ExprKind::Void(inner) => {
            expr_blocks(inner)
        }
        A::ExprKind::Coerce { expr: inner, .. } => expr_blocks(inner),
        A::ExprKind::Iterator(iterator) => {
            expr_blocks(&iterator.object) || expr_blocks(&iterator.index)
        }
        A::ExprKind::Object(fields) => fields.iter().any(|(_, value)| expr_blocks(value)),
        A::ExprKind::Function(function) => function_blocks(function),
        A::ExprKind::Member { base, selector } => {
            expr_blocks(base) || selector_blocks(&selector.kind)
        }
        A::ExprKind::Qualified(qualified) => qualified_blocks(qualified),
        A::ExprKind::Call { callee, args } | A::ExprKind::New { callee, args } => {
            expr_blocks(callee) || args.iter().any(expr_blocks)
        }
        A::ExprKind::Assign { target, value, .. } => {
            is_trace_ident(target) || expr_blocks(target) || expr_blocks(value)
        }
        A::ExprKind::Binary { left, right, .. } => expr_blocks(left) || expr_blocks(right),
        A::ExprKind::Unary { op, operand } => {
            (matches!(
                op,
                A::UnOp::PreInc | A::UnOp::PreDec | A::UnOp::PostInc | A::UnOp::PostDec
            ) && is_trace_ident(operand))
                || expr_blocks(operand)
        }
        A::ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => expr_blocks(cond) || expr_blocks(then_branch) || expr_blocks(else_branch),
        A::ExprKind::Paren(items) => items.iter().any(expr_blocks),
        A::ExprKind::Delete(inner) => is_trace_ident(inner) || expr_blocks(inner),
        A::ExprKind::As { value, .. }
        | A::ExprKind::Is { value, .. }
        | A::ExprKind::InstanceOf { value, .. } => expr_blocks(value),
    }
}
