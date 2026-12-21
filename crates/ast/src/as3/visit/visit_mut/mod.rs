//! Mutable AST traversal (mirror of [`crate::as3::visit::Visit`]): each
//! `visit_*` default delegates to the matching `walk_*_mut`, which
//! matches every variant explicitly (no wildcard arm) and dispatches
//! to `visit_*` on children, in source order.

pub mod walk_decl;
pub mod walk_expr;
pub mod walk_stmt;

pub use walk_decl::{
    walk_case_mut, walk_catch_mut, walk_class_def_mut, walk_for_in_binding_mut, walk_for_init_mut,
    walk_function_def_mut, walk_function_sig_mut, walk_import_mut, walk_interface_def_mut,
    walk_interface_member_mut, walk_meta_data_mut, walk_package_item_mut, walk_package_mut,
    walk_param_mut, walk_qualified_mut, walk_selector_kind_mut, walk_selector_mut,
    walk_type_ref_mut, walk_var_binding_mut, walk_var_def_mut,
};
pub use walk_expr::{walk_expr_mut, walk_xml_doc_mut, walk_xml_node_mut};
pub use walk_stmt::{walk_program_mut, walk_stmt_mut};

use crate::as3::ast::{
    Case, Catch, ClassDef, Expr, ForInBinding, ForInit, FunctionDef, FunctionSig, Import,
    InterfaceDef, InterfaceMember, MetaData, Package, PackageItem, Param, Program, Qualified,
    Selector, SelectorKind, Stmt, TypeRef, VarBinding, VarDef,
};

/// Mutable AST visitor. Override the `visit_*` methods you care
/// about; each default delegates to the matching `walk_*_mut`.
pub trait VisitMut {
    /// Visit a whole compilation unit.
    fn visit_program(&mut self, node: &mut Program) {
        walk_program_mut(self, node);
    }
    /// Visit a `package` block.
    fn visit_package(&mut self, node: &mut Package) {
        walk_package_mut(self, node);
    }
    /// Visit one package item (import or statement).
    fn visit_package_item(&mut self, node: &mut PackageItem) {
        walk_package_item_mut(self, node);
    }
    /// Visit an `import` node (leaf).
    fn visit_import(&mut self, node: &mut Import) {
        walk_import_mut(self, node);
    }
    /// Visit a statement.
    fn visit_stmt(&mut self, node: &mut Stmt) {
        walk_stmt_mut(self, node);
    }
    /// Visit an expression.
    fn visit_expr(&mut self, node: &mut Expr) {
        walk_expr_mut(self, node);
    }
    /// Visit a class declaration.
    fn visit_class_def(&mut self, node: &mut ClassDef) {
        walk_class_def_mut(self, node);
    }
    /// Visit an interface declaration.
    fn visit_interface_def(&mut self, node: &mut InterfaceDef) {
        walk_interface_def_mut(self, node);
    }
    /// Visit one interface member.
    fn visit_interface_member(&mut self, node: &mut InterfaceMember) {
        walk_interface_member_mut(self, node);
    }
    /// Visit a function declaration or literal.
    fn visit_function_def(&mut self, node: &mut FunctionDef) {
        walk_function_def_mut(self, node);
    }
    /// Visit a function signature (parameter list + return type).
    fn visit_function_sig(&mut self, node: &mut FunctionSig) {
        walk_function_sig_mut(self, node);
    }
    /// Visit one formal parameter.
    fn visit_param(&mut self, node: &mut Param) {
        walk_param_mut(self, node);
    }
    /// Visit a `var`/`const` declaration.
    fn visit_var_def(&mut self, node: &mut VarDef) {
        walk_var_def_mut(self, node);
    }
    /// Visit one `var` binding.
    fn visit_var_binding(&mut self, node: &mut VarBinding) {
        walk_var_binding_mut(self, node);
    }
    /// Visit one `case`/`default` arm.
    fn visit_case(&mut self, node: &mut Case) {
        walk_case_mut(self, node);
    }
    /// Visit one `catch` clause.
    fn visit_catch(&mut self, node: &mut Catch) {
        walk_catch_mut(self, node);
    }
    /// Visit a `for` initializer.
    fn visit_for_init(&mut self, node: &mut ForInit) {
        walk_for_init_mut(self, node);
    }
    /// Visit a `for-in` binding.
    fn visit_for_in_binding(&mut self, node: &mut ForInBinding) {
        walk_for_in_binding_mut(self, node);
    }
    /// Visit a member selector.
    fn visit_selector(&mut self, node: &mut Selector) {
        walk_selector_mut(self, node);
    }
    /// Visit a selector shape.
    fn visit_selector_kind(&mut self, node: &mut SelectorKind) {
        walk_selector_kind_mut(self, node);
    }
    /// Visit a qualified name.
    fn visit_qualified(&mut self, node: &mut Qualified) {
        walk_qualified_mut(self, node);
    }
    /// Visit a type expression.
    fn visit_type_ref(&mut self, node: &mut TypeRef) {
        walk_type_ref_mut(self, node);
    }
    /// Visit one metadata annotation (leaf: key/value text only).
    fn visit_meta_data(&mut self, node: &mut MetaData) {
        walk_meta_data_mut(self, node);
    }
    /// Visit one E4X literal document.
    fn visit_xml_doc(&mut self, node: &mut crate::xml::XmlDoc<Box<Expr>>) {
        walk_xml_doc_mut(self, node);
    }
    /// Visit one E4X tree node.
    fn visit_xml_node(&mut self, node: &mut crate::xml::XmlNode<Box<Expr>>) {
        walk_xml_node_mut(self, node);
    }
}
