//! AST walk behind [`super::SourceHints`] (see the parent module docs).

use super::SourceHints;
use ash_asc_parser::ast::StmtKind;
use ash_asc_parser::ast::{
    Catch, Expr, ExprKind, FunctionDef, InterfaceMember, PackageItem, Param, Program, Qualified,
    Selector, SelectorKind, Stmt, TypeRef, VarBinding,
};

pub(super) fn scan_program(program: &Program, hints: &mut SourceHints) {
    for package in &program.packages {
        let name = package.name.map_or_default(|s| s.to_string());
        if !hints.packages.contains(&name) {
            hints.packages.push(name);
        }
        for item in &package.items {
            match item {
                PackageItem::Import(import) => scan_import(import.path, hints),
                PackageItem::Stmt(stmt) => scan_stmt(stmt, hints),
            }
        }
    }
    for stmt in &program.statements {
        scan_stmt(stmt, hints);
    }
}

fn scan_import(path: ash_asc_parser::ast::ImportPath, hints: &mut SourceHints) {
    match path.wildcard_package() {
        Some(pkg) => hints.push_package(pkg.as_str().to_string()),
        None if path.is_bare() => {
            if let Some(name) = path.name() {
                hints.push_bare(name.as_str());
            }
        }
        None => hints.push_qname(path.to_string()),
    }
}

/// Every prefix of a dotted chain may name the sibling file.
fn push_chain(hints: &mut SourceHints, segments: &[String]) {
    for end in 1..=segments.len() {
        hints.push_qname(segments[..end].join("."));
    }
}

/// Dotted member-chain segments, or `None` when the base is not a chain.
fn chain_segments(expr: &Expr) -> Option<Vec<String>> {
    match &expr.kind {
        ExprKind::Ident(name) => Some(vec![name.to_string()]),
        ExprKind::Member { base, selector } => {
            let mut segments = chain_segments(base)?;
            match &selector.kind {
                SelectorKind::Name(name) => segments.push(name.to_string()),
                SelectorKind::Qualified(qualified) => {
                    segments.push(qualified.name?.to_string());
                }
                _ => return None,
            }
            Some(segments)
        }
        _ => None,
    }
}

pub(super) fn scan_stmt(stmt: &Stmt, hints: &mut SourceHints) {
    match &stmt.kind {
        StmtKind::Block(stmts) => scan_block(stmts, hints),
        StmtKind::Expr(expr) | StmtKind::Throw(expr) | StmtKind::DefaultXmlNamespace(expr) => {
            scan_expr(expr, hints);
        }
        // No references to pull: empty/broken statements, `include`
        // (inlined, not staged), pragmas, binary/program placeholders —
        // and `use namespace N` (the use is recorded, so the
        // binding-precise pass probes `N` exactly when nothing binds it).
        StmtKind::Empty
        | StmtKind::Break { .. }
        | StmtKind::Continue { .. }
        | StmtKind::Include(_)
        | StmtKind::UsePragma(_)
        | StmtKind::BinaryDef(_)
        | StmtKind::RawText(_)
        | StmtKind::Placeholder(_)
        | StmtKind::Comment(_)
        | StmtKind::Error(_)
        | StmtKind::UseNamespace { .. } => {}
        StmtKind::Var(def) => {
            for binding in &def.bindings {
                scan_binding(binding, hints);
            }
        }
        StmtKind::Function(function) => scan_function(function, hints),
        StmtKind::Class(class) => {
            if let Some(base) = &class.base {
                scan_type(base, hints);
            }
            for iface in &class.interfaces {
                scan_type(iface, hints);
            }
            scan_block(&class.members, hints);
        }
        StmtKind::Interface(iface) => {
            for base in &iface.bases {
                scan_type(base, hints);
            }
            for member in &iface.members {
                match member {
                    InterfaceMember::Method { sig, .. } => scan_sig(sig, hints),
                    InterfaceMember::Init(stmts) => scan_block(stmts, hints),
                }
            }
        }
        StmtKind::Return { expr, .. } => {
            if let Some(expr) = expr {
                scan_expr(expr, hints);
            }
        }
        StmtKind::Labeled { body, .. } => scan_stmt(body, hints),
        StmtKind::Import(import) => scan_import(import.path, hints),
        StmtKind::SuperCall { args, .. } => scan_exprs(args, hints),
        StmtKind::With { target, body } => {
            scan_expr(target, hints);
            scan_stmt(body, hints);
        }
        StmtKind::NamespaceDef { value, .. } => {
            if let Some(value) = value {
                scan_expr(value, hints);
            }
        }
        StmtKind::If { .. }
        | StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::For { .. }
        | StmtKind::ForIn { .. }
        | StmtKind::Switch { .. }
        | StmtKind::Try { .. } => super::control::scan_control(stmt, hints),
    }
}

/// Branching/looping statements live in [`super::control`] (keeps this
/// walker under the complexity cap; behavior is unchanged).
pub(super) fn scan_block(stmts: &[Stmt], hints: &mut SourceHints) {
    for stmt in stmts {
        scan_stmt(stmt, hints);
    }
}

pub(super) fn scan_binding(binding: &VarBinding, hints: &mut SourceHints) {
    if let Some(ty) = &binding.ty {
        scan_type(ty, hints);
    }
    if let Some(init) = &binding.init {
        scan_expr(init, hints);
    }
}

fn scan_function(function: &FunctionDef, hints: &mut SourceHints) {
    scan_sig(&function.sig, hints);
    if let Some(body) = &function.body {
        scan_block(body, hints);
    }
}

fn scan_sig(sig: &ash_asc_parser::ast::FunctionSig, hints: &mut SourceHints) {
    for param in &sig.params {
        scan_param(param, hints);
    }
    if let Some(ty) = &sig.return_type {
        scan_type(ty, hints);
    }
}

fn scan_param(param: &Param, hints: &mut SourceHints) {
    if let Some(ty) = &param.ty {
        scan_type(ty, hints);
    }
    if let Some(default) = &param.default {
        scan_expr(default, hints);
    }
}

pub(super) fn scan_catch(catch: &Catch, hints: &mut SourceHints) {
    scan_param(&catch.param, hints);
    scan_stmt(&catch.body, hints);
}

fn scan_type(ty: &TypeRef, hints: &mut SourceHints) {
    if !ty.is_star() && !ty.is_void() && (ty.is_dotted() || ty.has_qualified()) {
        push_chain(
            hints,
            &ty.head_dotted()
                .split('.')
                .map(str::to_string)
                .collect::<Vec<_>>(),
        );
    }
    // Bare annotations probe through the binding-precise pass only.
    for arg in ty.args() {
        scan_type(arg, hints);
    }
}

pub(super) fn scan_exprs(exprs: &[Expr], hints: &mut SourceHints) {
    for expr in exprs {
        scan_expr(expr, hints);
    }
}

pub(super) fn scan_expr(expr: &Expr, hints: &mut SourceHints) {
    match &expr.kind {
        // Nothing to pull: literals, `this`/`super`, recovered errors —
        // and bare idents, which probe through the binding-precise pass
        // only (a bound name never names a sibling).
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Regex { .. }
        | ExprKind::This
        | ExprKind::Super
        | ExprKind::Undefined
        | ExprKind::NaN
        | ExprKind::DecimalNaN
        | ExprKind::Decimal(_)
        | ExprKind::RawText(_)
        | ExprKind::Placeholder(_)
        | ExprKind::Error(_)
        | ExprKind::Ident(_) => {}
        ExprKind::PseudoCall { args, .. } => scan_exprs(args, hints),
        ExprKind::Qualified(qualified) => scan_qualified(qualified, hints),
        ExprKind::Member { base, selector } => {
            if let Some(segments) = chain_segments(expr) {
                push_chain(hints, &segments);
            } else {
                scan_expr(base, hints);
            }
            scan_selector(selector, hints);
        }
        ExprKind::Call { callee, args } => {
            scan_callee(callee, hints);
            scan_exprs(args, hints);
        }
        ExprKind::New { callee, args } => {
            // `new` targets probe through the binding-precise pass (a bound
            // name never names a sibling); dotted callees resolve as paths.
            if !matches!(&callee.kind, ExprKind::Ident(_)) {
                scan_callee(callee, hints);
            }
            scan_exprs(args, hints);
        }
        ExprKind::Assign { target, value, .. } => {
            scan_expr(target, hints);
            scan_expr(value, hints);
        }
        ExprKind::Binary { left, right, .. } => {
            scan_expr(left, hints);
            scan_expr(right, hints);
        }
        ExprKind::Unary { operand, .. } => scan_expr(operand, hints),
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            scan_expr(cond, hints);
            scan_expr(then_branch, hints);
            scan_expr(else_branch, hints);
        }
        ExprKind::Paren(exprs) | ExprKind::Array(exprs) => scan_exprs(exprs, hints),
        ExprKind::Object(fields) => {
            for (_, value) in fields {
                scan_expr(value, hints);
            }
        }
        ExprKind::Function(function) => scan_function(function, hints),
        ExprKind::Vector { ty, items } => {
            scan_type(ty, hints);
            scan_exprs(items, hints);
        }
        ExprKind::Box(inner)
        | ExprKind::ToObject(inner)
        | ExprKind::Delete(inner)
        | ExprKind::Void(inner)
        | ExprKind::Coerce { expr: inner, .. } => scan_expr(inner, hints),
        ExprKind::Iterator(iterator) => {
            scan_expr(&iterator.object, hints);
            scan_expr(&iterator.index, hints);
        }
        ExprKind::Xml { root, .. } => {
            for inner in root.holes() {
                scan_expr(inner, hints);
            }
        }
        ExprKind::As { value, ty }
        | ExprKind::Is { value, ty }
        | ExprKind::InstanceOf { value, ty } => {
            scan_expr(value, hints);
            scan_type(ty, hints);
        }
    }
}

/// One member-access selector: index/filter/type operands can name
/// siblings; plain and descendant names cannot.
fn scan_selector(selector: &Selector, hints: &mut SourceHints) {
    scan_selector_kind(&selector.kind, hints);
}

fn scan_selector_kind(kind: &SelectorKind, hints: &mut SourceHints) {
    match kind {
        SelectorKind::Name(_) | SelectorKind::Descendants(_) => {}
        SelectorKind::NullCond(inner) => scan_selector_kind(inner, hints),
        SelectorKind::Computed(index) => scan_expr(index, hints),
        SelectorKind::Qualified(qualified) => scan_qualified(qualified, hints),
        SelectorKind::Filter(conds) => scan_exprs(conds, hints),
        SelectorKind::ApplyType(args) => {
            for arg in args {
                scan_type(arg, hints);
            }
        }
    }
}

/// Call/`new` callee: dotted chains resolve as paths, anything else walks.
fn scan_callee(callee: &Expr, hints: &mut SourceHints) {
    if let Some(segments) = chain_segments(callee) {
        push_chain(hints, &segments);
    } else {
        scan_expr(callee, hints);
    }
}

fn scan_qualified(qualified: &Qualified, hints: &mut SourceHints) {
    if let Some(qualifier) = &qualified.qualifier {
        // Qualifier heads probe through the binding-precise pass (a bound
        // namespace never names a sibling).
        if !matches!(&qualifier.kind, ExprKind::Ident(_)) {
            scan_expr(qualifier, hints);
        }
    }
    if let Some(computed) = &qualified.computed {
        scan_expr(computed, hints);
    }
}
