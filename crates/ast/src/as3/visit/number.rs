//! Post-parse node numbering: assign per-file [`NodeId`]s in
//! deterministic parse (source) order.
//!
//! Ids are assigned by this whole-program walk after parsing, never
//! inside the Chumsky combinators: speculative/backtracking parses
//! must not burn ids nondeterministically, and parallel parsing of
//! many files must yield the same ids as sequential parsing.
//! [`UNNUMBERED_NODE`] (`0`) is never assigned here (numbering starts
//! at 1), so hand-built or lowered trees keep `0` until numbered.

use super::visit_mut::{
    VisitMut, walk_case_mut, walk_catch_mut, walk_class_def_mut, walk_expr_mut,
    walk_function_def_mut, walk_import_mut, walk_interface_def_mut, walk_interface_member_mut,
    walk_package_mut, walk_param_mut, walk_program_mut, walk_stmt_mut, walk_var_binding_mut,
    walk_var_def_mut,
};
use crate::as3::ast::{
    Case, Catch, ClassDef, Expr, FunctionDef, Import, InterfaceDef, InterfaceMember, Package,
    Param, Program, Stmt, VarBinding, VarDef,
};
use ash_ids::NodeId;

/// Assign every numbered node in `program` its per-file id, in
/// source (pre-order) order: the program/package/import roots,
/// `Expr`, `Stmt`, case/catch arms, class/interface methods,
/// class/interface/function/var declarations, parameters, and var
/// bindings. Idempotent on an already-numbered tree (same walk,
/// same ids). Inline carriers without ids (`TypeRef`, `Selector`,
/// `Qualified`, metadata) stay unnumbered by design: numbering
/// them would shift every later id for no lookup benefit.
pub fn number_nodes(program: &mut Program) {
    Numberer { next: 1 }.visit_program(program);
}

struct Numberer {
    next: u32,
}

impl Numberer {
    fn assign(&mut self) -> NodeId {
        let id = NodeId::new(self.next);
        self.next = self.next.wrapping_add(1);
        id
    }
}

impl VisitMut for Numberer {
    fn visit_program(&mut self, node: &mut Program) {
        node.id = self.assign();
        walk_program_mut(self, node);
    }

    fn visit_package(&mut self, node: &mut Package) {
        node.id = self.assign();
        walk_package_mut(self, node);
    }

    fn visit_import(&mut self, node: &mut Import) {
        node.id = self.assign();
        walk_import_mut(self, node);
    }

    fn visit_case(&mut self, node: &mut Case) {
        node.id = self.assign();
        walk_case_mut(self, node);
    }

    fn visit_catch(&mut self, node: &mut Catch) {
        node.id = self.assign();
        walk_catch_mut(self, node);
    }

    fn visit_interface_member(&mut self, node: &mut InterfaceMember) {
        if let InterfaceMember::Method { id, .. } = node {
            *id = self.assign();
        }
        walk_interface_member_mut(self, node);
    }

    fn visit_expr(&mut self, node: &mut Expr) {
        node.id = self.assign();
        walk_expr_mut(self, node);
    }

    fn visit_stmt(&mut self, node: &mut Stmt) {
        node.id = self.assign();
        walk_stmt_mut(self, node);
    }

    fn visit_class_def(&mut self, node: &mut ClassDef) {
        node.id = self.assign();
        walk_class_def_mut(self, node);
    }

    fn visit_interface_def(&mut self, node: &mut InterfaceDef) {
        node.id = self.assign();
        walk_interface_def_mut(self, node);
    }

    fn visit_function_def(&mut self, node: &mut FunctionDef) {
        node.id = self.assign();
        walk_function_def_mut(self, node);
    }

    fn visit_var_def(&mut self, node: &mut VarDef) {
        node.id = self.assign();
        walk_var_def_mut(self, node);
    }

    fn visit_param(&mut self, node: &mut Param) {
        node.id = self.assign();
        walk_param_mut(self, node);
    }

    fn visit_var_binding(&mut self, node: &mut VarBinding) {
        node.id = self.assign();
        walk_var_binding_mut(self, node);
    }
}
