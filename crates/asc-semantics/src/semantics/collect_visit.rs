//! Semantics: collection visitor hub (FLEX-291 S1). The hand-written
//! `collect_*` recursion across `collect_stmt`/`collect_expr`/
//! `collect_decl`/`collect_ctrl`/`collect_assign`/`collect_load`/
//! `collect_interface` is now inherent methods on [`CollectVisitor`]
//! (one impl block per thematic file); this file holds the struct,
//! the single `Visit` impl delegating to them, and the current-scope
//! field the old `scope` parameters threaded by hand. Traversal
//! order is source order, matching the hand walks arm for arm;
//! scope switches (package/class/function/with/filter scopes) save
//! and restore `scope` at the same points the old code passed a
//! different `ScopeId` down.

use super::core::Resolver;
use super::symbols::ScopeId;
use asc_parser::ast::{ClassDef, Expr, FunctionDef, Import, InterfaceDef, Package, Stmt};
use asc_parser::visit::Visit;

/// Collection pass state for one source file: the resolver being
/// built plus the file index and the scope currently collecting.
pub(crate) struct CollectVisitor<'r> {
    pub(crate) resolver: &'r mut Resolver,
    pub(crate) file: usize,
    pub(crate) scope: ScopeId,
    /// Dotted name of the class whose direct import members are being
    /// collected (`None` at every other site); stamped onto the
    /// recorded import uses so the typed facts can tell class-body
    /// imports from package imports (FLEX-330).
    pub(crate) class_body: Option<String>,
}

impl<'r> CollectVisitor<'r> {
    pub(crate) fn new(resolver: &'r mut Resolver, file: usize, scope: ScopeId) -> Self {
        Self {
            resolver,
            file,
            scope,
            class_body: None,
        }
    }
}

impl<'ast> Visit<'ast> for CollectVisitor<'_> {
    fn visit_package(&mut self, node: &'ast Package) {
        self.collect_package(node);
    }

    fn visit_stmt(&mut self, node: &'ast Stmt) {
        self.collect_stmt(node);
    }

    fn visit_expr(&mut self, node: &'ast Expr) {
        self.collect_expr(node);
    }

    fn visit_class_def(&mut self, node: &'ast ClassDef) {
        self.collect_class(node);
    }

    fn visit_interface_def(&mut self, node: &'ast InterfaceDef) {
        self.collect_interface(node);
    }

    fn visit_function_def(&mut self, node: &'ast FunctionDef) {
        self.collect_function(node);
    }

    fn visit_import(&mut self, node: &'ast Import) {
        self.collect_import(node);
    }
}
