//! Default immutable expression walk: every [`ExprKind`] variant,
//! explicitly, in source order.

use super::Visit;
use crate::as3::ast::{Expr, ExprKind, ObjectKey};
use crate::xml::{XmlAttrValue, XmlDoc, XmlElement, XmlFragment, XmlName, XmlNode};

/// Walk one expression: dispatch to the visitor's `visit_expr` is the
/// caller's job; this matches the kind and visits every child.
pub fn walk_expr<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast Expr) {
    match &node.kind {
        ExprKind::Null
        | ExprKind::Bool(_)
        | ExprKind::Number(_)
        | ExprKind::Str(_)
        | ExprKind::Regex { .. }
        | ExprKind::Error(_)
        | ExprKind::Undefined
        | ExprKind::NaN
        | ExprKind::DecimalNaN
        | ExprKind::Decimal(_)
        | ExprKind::RawText(_)
        | ExprKind::Placeholder(_)
        | ExprKind::This
        | ExprKind::Super
        | ExprKind::Ident(_) => {}
        ExprKind::PseudoCall { args, .. } => {
            for arg in args {
                v.visit_expr(arg);
            }
        }
        ExprKind::Xml { root, .. } => {
            v.visit_xml_doc(root);
        }
        ExprKind::Vector { ty, items } => {
            v.visit_type_ref(ty);
            for item in items {
                v.visit_expr(item);
            }
        }
        ExprKind::Box(inner)
        | ExprKind::ToObject(inner)
        | ExprKind::Delete(inner)
        | ExprKind::Void(inner) => v.visit_expr(inner),
        ExprKind::Coerce { expr, target } => {
            v.visit_expr(expr);
            v.visit_type_ref(target);
        }
        ExprKind::Iterator(iterator) => {
            v.visit_expr(&iterator.object);
            v.visit_expr(&iterator.index);
        }
        ExprKind::Array(items) | ExprKind::Paren(items) => {
            for item in items {
                v.visit_expr(item);
            }
        }
        ExprKind::Object(fields) => {
            for (key, value) in fields {
                if let ObjectKey::Computed { expr, .. } = key {
                    v.visit_expr(expr);
                }
                v.visit_expr(value);
            }
        }
        ExprKind::Function(function) => v.visit_function_def(function),
        ExprKind::Qualified(qualified) => v.visit_qualified(qualified),
        ExprKind::Member { base, selector } => {
            v.visit_expr(base);
            v.visit_selector(selector);
        }
        ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
            v.visit_expr(callee);
            for arg in args {
                v.visit_expr(arg);
            }
        }
        ExprKind::Assign { target, value, .. } => {
            v.visit_expr(target);
            v.visit_expr(value);
        }
        ExprKind::Binary { left, right, .. } => {
            v.visit_expr(left);
            v.visit_expr(right);
        }
        ExprKind::Unary { operand, .. } => v.visit_expr(operand),
        ExprKind::Conditional {
            cond,
            then_branch,
            else_branch,
        } => {
            v.visit_expr(cond);
            v.visit_expr(then_branch);
            v.visit_expr(else_branch);
        }
        ExprKind::As { value, ty }
        | ExprKind::Is { value, ty }
        | ExprKind::InstanceOf { value, ty } => {
            v.visit_expr(value);
            v.visit_type_ref(ty);
        }
    }
}

/// Walk one E4X document: its root node.
pub fn walk_xml_doc<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast XmlDoc<Box<Expr>>) {
    v.visit_xml_node(&node.root);
}

fn walk_xml_name<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, name: &'ast XmlName<Box<Expr>>) {
    if let XmlName::Computed(hole) = name {
        v.visit_expr(hole);
    }
}

fn walk_xml_element<'ast, V: Visit<'ast> + ?Sized>(
    v: &mut V,
    element: &'ast XmlElement<Box<Expr>>,
) {
    walk_xml_name(v, &element.name);
    for attr in &element.attrs {
        walk_xml_name(v, &attr.name);
        if let Some(XmlAttrValue::Hole(hole)) = &attr.value {
            v.visit_expr(hole);
        }
    }
    for child in &element.children {
        v.visit_xml_node(child);
    }
    if let Some(name) = &element.close_name {
        walk_xml_name(v, name);
    }
}

fn walk_xml_fragment<'ast, V: Visit<'ast> + ?Sized>(
    v: &mut V,
    fragment: &'ast XmlFragment<Box<Expr>>,
) {
    for child in &fragment.children {
        v.visit_xml_node(child);
    }
    if let Some(name) = &fragment.close_name {
        walk_xml_name(v, name);
    }
}

/// Walk one E4X tree node: holes in document order.
pub fn walk_xml_node<'ast, V: Visit<'ast> + ?Sized>(v: &mut V, node: &'ast XmlNode<Box<Expr>>) {
    match node {
        XmlNode::Element(element) => walk_xml_element(v, element),
        XmlNode::Fragment(fragment) => walk_xml_fragment(v, fragment),
        XmlNode::Hole(hole) => v.visit_expr(hole),
        XmlNode::Text { .. }
        | XmlNode::CData { .. }
        | XmlNode::Comment { .. }
        | XmlNode::Pi { .. }
        | XmlNode::Decl { .. }
        | XmlNode::Raw { .. } => {}
    }
}
