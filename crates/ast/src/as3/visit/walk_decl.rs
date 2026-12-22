//! Default immutable declaration walks: class/interface/function/
//! var declarations, parameters, bindings, and the small carrier
//! nodes (case, catch, selectors, types, metadata). Every variant
//! matched explicitly; children visited in source order.

use super::Visit;
use crate::as3::ast::TypeKind;
use crate::as3::ast::{
    Case, Catch, ClassDef, ForInBinding, ForInit, FunctionDef, FunctionSig, Import, InterfaceDef,
    InterfaceMember, MetaData, Package, PackageItem, Param, Qualified, Selector, SelectorKind,
    TypeRef, VarBinding, VarDef,
};

/// Walk a `package` block's items in order.
pub fn walk_package<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Package) {
    for item in &node.items {
        v.visit_package_item(item);
    }
}

/// Walk one package item.
pub fn walk_package_item<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast PackageItem) {
    match node {
        PackageItem::Import(import) => v.visit_import(import),
        PackageItem::Stmt(stmt) => v.visit_stmt(stmt),
    }
}

/// Walk an `import` node (leaf: path text plus spans only).
pub fn walk_import<'ast, V: Visit<'ast> + ?Sized>(_v: &mut V, _node: &'ast Import) {}

/// Walk a class declaration: metadata, base/interfaces, members.
pub fn walk_class_def<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast ClassDef) {
    for meta in &node.metadata {
        v.visit_meta_data(meta);
    }
    if let Some(base) = &node.base {
        v.visit_type_ref(base);
    }
    for interface in &node.interfaces {
        v.visit_type_ref(interface);
    }
    for member in &node.members {
        v.visit_stmt(member);
    }
}

/// Walk an interface declaration: metadata, bases, members.
pub fn walk_interface_def<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast InterfaceDef) {
    for meta in &node.metadata {
        v.visit_meta_data(meta);
    }
    for base in &node.bases {
        v.visit_type_ref(base);
    }
    for member in &node.members {
        v.visit_interface_member(member);
    }
}

/// Walk one interface member.
pub fn walk_interface_member<'ast, V: Visit<'ast> + ?Sized>(
    v: &mut V,
    node: &'ast InterfaceMember,
) {
    match node {
        InterfaceMember::Method { metadata, sig, .. } => {
            for meta in metadata {
                v.visit_meta_data(meta);
            }
            v.visit_function_sig(sig);
        }
        InterfaceMember::Init(stmts) => {
            for stmt in stmts {
                v.visit_stmt(stmt);
            }
        }
    }
}

/// Walk a function declaration: metadata, signature, body.
pub fn walk_function_def<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast FunctionDef) {
    for meta in &node.metadata {
        v.visit_meta_data(meta);
    }
    v.visit_function_sig(&node.sig);
    if let Some(body) = &node.body {
        for stmt in body {
            v.visit_stmt(stmt);
        }
    }
}

/// Walk a function signature: parameters, then return type.
pub fn walk_function_sig<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast FunctionSig) {
    for param in &node.params {
        v.visit_param(param);
    }
    if let Some(return_type) = &node.return_type {
        v.visit_type_ref(return_type);
    }
}

/// Walk one formal parameter: type annotation, then default value.
pub fn walk_param<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Param) {
    if let Some(ty) = &node.ty {
        v.visit_type_ref(ty);
    }
    if let Some(default) = &node.default {
        v.visit_expr(default);
    }
}

/// Walk a `var`/`const` declaration: metadata, then bindings.
pub fn walk_var_def<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast VarDef) {
    for meta in &node.metadata {
        v.visit_meta_data(meta);
    }
    for binding in &node.bindings {
        v.visit_var_binding(binding);
    }
}

/// Walk one `var` binding: type annotation, then initializer.
pub fn walk_var_binding<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast VarBinding) {
    if let Some(ty) = &node.ty {
        v.visit_type_ref(ty);
    }
    if let Some(init) = &node.init {
        v.visit_expr(init);
    }
}

/// Walk one `case`/`default` arm: value, then body statements.
pub fn walk_case<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Case) {
    if let Some(value) = &node.value {
        v.visit_expr(value);
    }
    for stmt in &node.body {
        v.visit_stmt(stmt);
    }
}

/// Walk one `catch` clause: parameter, then body.
pub fn walk_catch<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Catch) {
    v.visit_param(&node.param);
    v.visit_stmt(&node.body);
}

/// Walk a `for` initializer.
pub fn walk_for_init<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast ForInit) {
    match node {
        ForInit::Var(var_def) => v.visit_var_def(var_def),
        ForInit::Expr(expr) => v.visit_expr(expr),
    }
}

/// Walk a `for-in` binding.
pub fn walk_for_in_binding<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast ForInBinding) {
    match node {
        ForInBinding::Var(var_def) => v.visit_var_def(var_def),
        ForInBinding::Expr(expr) => v.visit_expr(expr),
    }
}

/// Walk a member selector (span plus shape).
pub fn walk_selector<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Selector) {
    v.visit_selector_kind(&node.kind);
}

/// Walk a selector shape.
pub fn walk_selector_kind<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast SelectorKind) {
    match node {
        SelectorKind::Name(_) => {}
        SelectorKind::Computed(expr) => v.visit_expr(expr),
        SelectorKind::Qualified(qualified) => v.visit_qualified(qualified),
        SelectorKind::Descendants(inner) | SelectorKind::NullCond(inner) => {
            v.visit_selector_kind(inner);
        }
        SelectorKind::Filter(exprs) => {
            for expr in exprs {
                v.visit_expr(expr);
            }
        }
        SelectorKind::ApplyType(types) => {
            for ty in types {
                v.visit_type_ref(ty);
            }
        }
    }
}

/// Walk a qualified name: qualifier expression, then computed key.
pub fn walk_qualified<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Qualified) {
    if let Some(qualifier) = &node.qualifier {
        v.visit_expr(qualifier);
    }
    if let Some(computed) = &node.computed {
        v.visit_expr(computed);
    }
}

/// Walk a type reference: apply base then applied-type arguments.
pub fn walk_type_ref<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast TypeRef) {
    if let TypeKind::Apply { base, args } = &node.kind {
        v.visit_type_ref(base);
        for arg in args {
            v.visit_type_ref(arg);
        }
    }
}

/// Walk one metadata annotation (leaf: id plus key/value text).
pub fn walk_meta_data<'ast, V: Visit<'ast> + ?Sized>(_v: &mut V, _node: &'ast MetaData) {}
