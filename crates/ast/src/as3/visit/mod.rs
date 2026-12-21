//! AST traversal (`syn`-style visitor).
//!
//! [`Visit`] walks an immutable tree; [`VisitMut`] (in [`visit_mut`])
//! walks a mutable one. Each `walk_*` free function matches every
//! variant of its node type explicitly (no wildcard arm), so adding
//! an AST variant is a compile error in exactly one place per
//! direction. Overrides call the matching `walk_*` to recurse.
//!
//! The default walk order is source (parse) order: a parent is
//! visited before its children, children left-to-right as written.
//! The post-parse numbering pass ([`number_nodes`]) relies on this
//! order for deterministic per-file [`NodeId`]s.
//!
//! [`VisitMut`]: visit_mut::VisitMut
//! [`NodeId`]: ash_ids::NodeId

pub mod number;
pub mod visit_mut;
pub mod walk_decl;
pub mod walk_expr;
pub mod walk_stmt;

pub use number::number_nodes;
pub use walk_decl::{
    walk_case, walk_catch, walk_class_def, walk_for_in_binding, walk_for_init, walk_function_def,
    walk_function_sig, walk_import, walk_interface_def, walk_interface_member, walk_meta_data,
    walk_package, walk_package_item, walk_param, walk_qualified, walk_selector, walk_selector_kind,
    walk_type_ref, walk_var_binding, walk_var_def,
};
pub use walk_expr::{walk_expr, walk_xml_doc, walk_xml_node};
pub use walk_stmt::{walk_program, walk_stmt};

use crate::as3::ast::{
    Case, Catch, ClassDef, Expr, ForInBinding, ForInit, FunctionDef, FunctionSig, Import,
    InterfaceDef, InterfaceMember, MetaData, Package, PackageItem, Param, Program, Qualified,
    Selector, SelectorKind, Stmt, TypeRef, VarBinding, VarDef,
};

/// Immutable AST visitor. Override the `visit_*` methods you care
/// about; each default delegates to the matching `walk_*`, which
/// dispatches to `visit_*` on children (so overrides compose).
pub trait Visit<'ast> {
    /// Visit a whole compilation unit.
    fn visit_program(&mut self, node: &'ast Program) {
        walk_program(self, node);
    }
    /// Visit a `package` block.
    fn visit_package(&mut self, node: &'ast Package) {
        walk_package(self, node);
    }
    /// Visit one package item (import or statement).
    fn visit_package_item(&mut self, node: &'ast PackageItem) {
        walk_package_item(self, node);
    }
    /// Visit an `import` node (leaf).
    fn visit_import(&mut self, node: &'ast Import) {
        walk_import(self, node);
    }
    /// Visit a statement.
    fn visit_stmt(&mut self, node: &'ast Stmt) {
        walk_stmt(self, node);
    }
    /// Visit an expression.
    fn visit_expr(&mut self, node: &'ast Expr) {
        walk_expr(self, node);
    }
    /// Visit a class declaration.
    fn visit_class_def(&mut self, node: &'ast ClassDef) {
        walk_class_def(self, node);
    }
    /// Visit an interface declaration.
    fn visit_interface_def(&mut self, node: &'ast InterfaceDef) {
        walk_interface_def(self, node);
    }
    /// Visit one interface member.
    fn visit_interface_member(&mut self, node: &'ast InterfaceMember) {
        walk_interface_member(self, node);
    }
    /// Visit a function declaration or literal.
    fn visit_function_def(&mut self, node: &'ast FunctionDef) {
        walk_function_def(self, node);
    }
    /// Visit a function signature (parameter list + return type).
    fn visit_function_sig(&mut self, node: &'ast FunctionSig) {
        walk_function_sig(self, node);
    }
    /// Visit one formal parameter.
    fn visit_param(&mut self, node: &'ast Param) {
        walk_param(self, node);
    }
    /// Visit a `var`/`const` declaration.
    fn visit_var_def(&mut self, node: &'ast VarDef) {
        walk_var_def(self, node);
    }
    /// Visit one `var` binding.
    fn visit_var_binding(&mut self, node: &'ast VarBinding) {
        walk_var_binding(self, node);
    }
    /// Visit one `case`/`default` arm.
    fn visit_case(&mut self, node: &'ast Case) {
        walk_case(self, node);
    }
    /// Visit one `catch` clause.
    fn visit_catch(&mut self, node: &'ast Catch) {
        walk_catch(self, node);
    }
    /// Visit a `for` initializer.
    fn visit_for_init(&mut self, node: &'ast ForInit) {
        walk_for_init(self, node);
    }
    /// Visit a `for-in` binding.
    fn visit_for_in_binding(&mut self, node: &'ast ForInBinding) {
        walk_for_in_binding(self, node);
    }
    /// Visit a member selector.
    fn visit_selector(&mut self, node: &'ast Selector) {
        walk_selector(self, node);
    }
    /// Visit a selector shape.
    fn visit_selector_kind(&mut self, node: &'ast SelectorKind) {
        walk_selector_kind(self, node);
    }
    /// Visit a qualified name.
    fn visit_qualified(&mut self, node: &'ast Qualified) {
        walk_qualified(self, node);
    }
    /// Visit a type expression.
    fn visit_type_ref(&mut self, node: &'ast TypeRef) {
        walk_type_ref(self, node);
    }
    /// Visit one metadata annotation (leaf: key/value text only).
    fn visit_meta_data(&mut self, node: &'ast MetaData) {
        walk_meta_data(self, node);
    }
    /// Visit one E4X literal document.
    fn visit_xml_doc(&mut self, node: &'ast crate::xml::XmlDoc<Box<Expr>>) {
        walk_xml_doc(self, node);
    }
    /// Visit one E4X tree node.
    fn visit_xml_node(&mut self, node: &'ast crate::xml::XmlNode<Box<Expr>>) {
        walk_xml_node(self, node);
    }
}

/// Enclosing-context helper for visitors that need the innermost
/// enclosing function/class (the hand-written walkers threaded this
/// by hand). Push on entry to `visit_function_def`/`visit_class_def`
/// overrides, pop on exit; [`Self::current_function`] /
/// [`Self::current_class`] read the innermost frame.
#[derive(Clone, Debug, Default)]
pub struct Ctx<'ast> {
    functions: Vec<&'ast FunctionDef>,
    classes: Vec<&'ast ClassDef>,
}

impl<'ast> Ctx<'ast> {
    /// Empty context (script/package level).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Enter a function body scope.
    pub fn enter_function(&mut self, node: &'ast FunctionDef) {
        self.functions.push(node);
    }

    /// Leave the innermost function scope.
    pub fn leave_function(&mut self) {
        self.functions.pop();
    }

    /// Enter a class scope.
    pub fn enter_class(&mut self, node: &'ast ClassDef) {
        self.classes.push(node);
    }

    /// Leave the innermost class scope.
    pub fn leave_class(&mut self) {
        self.classes.pop();
    }

    /// Innermost enclosing function, if any.
    #[must_use]
    pub fn current_function(&self) -> Option<&'ast FunctionDef> {
        self.functions.last().copied()
    }

    /// Innermost enclosing class, if any.
    #[must_use]
    pub fn current_class(&self) -> Option<&'ast ClassDef> {
        self.classes.last().copied()
    }
}
