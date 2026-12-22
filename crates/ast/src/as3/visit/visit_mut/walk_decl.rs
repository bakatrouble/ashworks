//! Default mutable declaration walks (mirror of
//! [`crate::as3::visit::walk_decl`]): every variant matched explicitly,
//! children visited in source order.

use super::VisitMut;
use crate::as3::ast::TypeKind;
use crate::as3::ast::{
    Case, Catch, ClassDef, ForInBinding, ForInit, FunctionDef, FunctionSig, Import, InterfaceDef,
    InterfaceMember, MetaData, Package, PackageItem, Param, Qualified, Selector, SelectorKind,
    TypeRef, VarBinding, VarDef,
};

/// Walk a `package` block's items in order.
pub fn walk_package_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut Package) {
    for item in &mut node.items {
        v.visit_package_item(item);
    }
}

/// Walk one package item.
pub fn walk_package_item_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut PackageItem) {
    match node {
        PackageItem::Import(import) => v.visit_import(import),
        PackageItem::Stmt(stmt) => v.visit_stmt(stmt),
    }
}

/// Walk an `import` node (leaf).
pub fn walk_import_mut<V: VisitMut + ?Sized>(_v: &mut V, _node: &mut Import) {}

/// Walk a class declaration: metadata, base/interfaces, members.
pub fn walk_class_def_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut ClassDef) {
    for meta in &mut node.metadata {
        v.visit_meta_data(meta);
    }
    if let Some(base) = &mut node.base {
        v.visit_type_ref(base);
    }
    for interface in &mut node.interfaces {
        v.visit_type_ref(interface);
    }
    for member in &mut node.members {
        v.visit_stmt(member);
    }
}

/// Walk an interface declaration: metadata, bases, members.
pub fn walk_interface_def_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut InterfaceDef) {
    for meta in &mut node.metadata {
        v.visit_meta_data(meta);
    }
    for base in &mut node.bases {
        v.visit_type_ref(base);
    }
    for member in &mut node.members {
        v.visit_interface_member(member);
    }
}

/// Walk one interface member.
pub fn walk_interface_member_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut InterfaceMember) {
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
pub fn walk_function_def_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut FunctionDef) {
    for meta in &mut node.metadata {
        v.visit_meta_data(meta);
    }
    v.visit_function_sig(&mut node.sig);
    if let Some(body) = &mut node.body {
        for stmt in body {
            v.visit_stmt(stmt);
        }
    }
}

/// Walk a function signature: parameters, then return type.
pub fn walk_function_sig_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut FunctionSig) {
    for param in &mut node.params {
        v.visit_param(param);
    }
    if let Some(return_type) = &mut node.return_type {
        v.visit_type_ref(return_type);
    }
}

/// Walk one formal parameter: type annotation, then default value.
pub fn walk_param_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut Param) {
    if let Some(ty) = &mut node.ty {
        v.visit_type_ref(ty);
    }
    if let Some(default) = &mut node.default {
        v.visit_expr(default);
    }
}

/// Walk a `var`/`const` declaration: metadata, then bindings.
pub fn walk_var_def_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut VarDef) {
    for meta in &mut node.metadata {
        v.visit_meta_data(meta);
    }
    for binding in &mut node.bindings {
        v.visit_var_binding(binding);
    }
}

/// Walk one `var` binding: type annotation, then initializer.
pub fn walk_var_binding_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut VarBinding) {
    if let Some(ty) = &mut node.ty {
        v.visit_type_ref(ty);
    }
    if let Some(init) = &mut node.init {
        v.visit_expr(init);
    }
}

/// Walk one `case`/`default` arm: value, then body statements.
pub fn walk_case_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut Case) {
    if let Some(value) = &mut node.value {
        v.visit_expr(value);
    }
    for stmt in &mut node.body {
        v.visit_stmt(stmt);
    }
}

/// Walk one `catch` clause: parameter, then body.
pub fn walk_catch_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut Catch) {
    v.visit_param(&mut node.param);
    v.visit_stmt(&mut node.body);
}

/// Walk a `for` initializer.
pub fn walk_for_init_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut ForInit) {
    match node {
        ForInit::Var(var_def) => v.visit_var_def(var_def),
        ForInit::Expr(expr) => v.visit_expr(expr),
    }
}

/// Walk a `for-in` binding.
pub fn walk_for_in_binding_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut ForInBinding) {
    match node {
        ForInBinding::Var(var_def) => v.visit_var_def(var_def),
        ForInBinding::Expr(expr) => v.visit_expr(expr),
    }
}

/// Walk a member selector (span plus shape).
pub fn walk_selector_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut Selector) {
    v.visit_selector_kind(&mut node.kind);
}

/// Walk a selector shape.
pub fn walk_selector_kind_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut SelectorKind) {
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
pub fn walk_qualified_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut Qualified) {
    if let Some(qualifier) = &mut node.qualifier {
        v.visit_expr(qualifier);
    }
    if let Some(computed) = &mut node.computed {
        v.visit_expr(computed);
    }
}

/// Walk a type reference: apply base then applied-type arguments.
pub fn walk_type_ref_mut<V: VisitMut + ?Sized>(v: &mut V, node: &mut TypeRef) {
    if let TypeKind::Apply { base, args } = &mut node.kind {
        v.visit_type_ref(base);
        for arg in args {
            v.visit_type_ref(arg);
        }
    }
}

/// Walk one metadata annotation (leaf).
pub fn walk_meta_data_mut<V: VisitMut + ?Sized>(_v: &mut V, _node: &mut MetaData) {}
