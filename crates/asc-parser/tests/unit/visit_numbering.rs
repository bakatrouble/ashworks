//! `visit` + `number_nodes`: per-file ids assigned in parse order by
//! the post-parse numbering pass.

use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{
    Case, Catch, ClassDef, Expr, FunctionDef, Import, InterfaceDef, InterfaceMember, Package,
    Param, Program, Stmt, VarBinding, VarDef,
};
use ash_asc_parser::visit::Visit;
use ash_asc_parser::{ast, parser};

const SAMPLE: &str = "\
package demo {
    import flash.utils.ByteArray;
    public class Widget extends Base implements Worker {
        public var count:int = 0;
        var label:String;
        public function run(step:int = 1, tag:String):void {
            var total:int = step + 2;
            if (total > 0) { trace(total); } else { trace(tag); }
            for (var i:int = 0; i < 3; i++) { total += i; }
        }
        function helper():String { return label; }
    }
    function free(x:int):int { return x * 2; }
}
";

#[derive(Default)]
struct IdCollector {
    ids: Vec<NodeId>,
}

impl<'ast> Visit<'ast> for IdCollector {
    fn visit_program(&mut self, node: &'ast Program) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_program(self, node);
    }

    fn visit_package(&mut self, node: &'ast Package) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_package(self, node);
    }

    fn visit_import(&mut self, node: &'ast Import) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_import(self, node);
    }

    fn visit_case(&mut self, node: &'ast Case) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_case(self, node);
    }

    fn visit_catch(&mut self, node: &'ast Catch) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_catch(self, node);
    }

    fn visit_interface_member(&mut self, node: &'ast InterfaceMember) {
        if let InterfaceMember::Method { id, .. } = node {
            self.ids.push(*id);
        }
        ash_asc_parser::visit::walk_interface_member(self, node);
    }

    fn visit_expr(&mut self, node: &'ast Expr) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_expr(self, node);
    }

    fn visit_stmt(&mut self, node: &'ast Stmt) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_stmt(self, node);
    }

    fn visit_class_def(&mut self, node: &'ast ClassDef) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_class_def(self, node);
    }

    fn visit_interface_def(&mut self, node: &'ast InterfaceDef) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_interface_def(self, node);
    }

    fn visit_function_def(&mut self, node: &'ast FunctionDef) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_function_def(self, node);
    }

    fn visit_var_def(&mut self, node: &'ast VarDef) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_var_def(self, node);
    }

    fn visit_param(&mut self, node: &'ast Param) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_param(self, node);
    }

    fn visit_var_binding(&mut self, node: &'ast VarBinding) {
        self.ids.push(node.id);
        ash_asc_parser::visit::walk_var_binding(self, node);
    }
}

fn collect_ids(src: &str) -> Vec<NodeId> {
    let mut program = parser::parse(src).expect("fixture parses");
    let mut collector = IdCollector::default();
    collector.visit_program(&program);
    // Numbering is idempotent: renumbering restores the same ids.
    ash_asc_parser::number_nodes(&mut program);
    let mut again = IdCollector::default();
    again.visit_program(&program);
    assert_eq!(collector.ids, again.ids, "numbering must be deterministic");
    collector.ids
}

#[test]
fn parsed_nodes_are_numbered_in_walk_order() {
    let ids = collect_ids(SAMPLE);
    assert!(ids.len() > 20, "sample should have many nodes: {ids:?}");
    assert!(
        ids.iter().all(|id| *id != ast::UNNUMBERED_NODE),
        "every node numbered: {ids:?}"
    );
    let expected: Vec<NodeId> = (1..=u32::try_from(ids.len()).expect("len fits"))
        .map(NodeId::new)
        .collect();
    assert_eq!(ids, expected, "ids are 1..=n in source walk order");
}

#[test]
fn numbering_is_deterministic_across_parses() {
    assert_eq!(collect_ids(SAMPLE), collect_ids(SAMPLE));
}

#[test]
fn roots_cases_catches_and_interface_methods_are_numbered() {
    // Program/Package/Import take the first ids in pre-order; case,
    // catch and interface-method ids interleave in walk order with
    // no gaps across the whole numbered surface.
    let src = "\
package demo {
    import flash.utils.ByteArray;
    interface Worker { function run():void; }
    function f(x:int):void {
        switch (x) { case 1: break; default: break; }
        try { f(x); } catch (e:Error) { trace(e); }
    }
}
";
    let program = parser::parse(src).expect("fixture parses");
    assert_eq!(program.id, NodeId::new(1));
    assert_eq!(program.packages[0].id, NodeId::new(2));
    let mut collector = IdCollector::default();
    collector.visit_program(&program);
    let expected: Vec<NodeId> = (1..=u32::try_from(collector.ids.len()).expect("len fits"))
        .map(NodeId::new)
        .collect();
    assert_eq!(collector.ids, expected, "every numbered kind contiguous");
}

#[test]
fn hand_built_nodes_stay_unnumbered() {
    let expr = Expr::new(ast::ExprKind::Null, ash_asc_parser::lexer::Span::default());
    assert_eq!(expr.id, ast::UNNUMBERED_NODE);
    let stmt = Stmt::new(ast::StmtKind::Empty);
    assert_eq!(stmt.id, ast::UNNUMBERED_NODE);
}

struct ClassFnTracker<'ast> {
    ctx: ash_asc_parser::visit::Ctx<'ast>,
    seen: Vec<(
        Option<ash_asc_parser::Symbol>,
        Option<ash_asc_parser::Symbol>,
    )>,
}

impl Default for ClassFnTracker<'_> {
    fn default() -> Self {
        Self {
            ctx: ash_asc_parser::visit::Ctx::new(),
            seen: Vec::new(),
        }
    }
}

impl<'ast> Visit<'ast> for ClassFnTracker<'ast> {
    fn visit_class_def(&mut self, node: &'ast ClassDef) {
        self.ctx.enter_class(node);
        ash_asc_parser::visit::walk_class_def(self, node);
        self.ctx.leave_class();
    }

    fn visit_function_def(&mut self, node: &'ast FunctionDef) {
        self.ctx.enter_function(node);
        self.seen.push((
            self.ctx.current_class().map(|c| c.name),
            self.ctx.current_function().and_then(|f| f.name),
        ));
        ash_asc_parser::visit::walk_function_def(self, node);
        self.ctx.leave_function();
    }
}

#[test]
fn ctx_tracks_enclosing_class_and_function() {
    let program = parser::parse(SAMPLE).expect("fixture parses");
    let mut tracker = ClassFnTracker::default();
    tracker.visit_program(&program);
    assert!(tracker.ctx.current_class().is_none());
    assert!(tracker.ctx.current_function().is_none());
    let got: Vec<_> = tracker
        .seen
        .iter()
        .map(|(c, f)| (c.as_deref(), f.as_deref()))
        .collect();
    assert_eq!(
        got,
        vec![
            (Some("Widget"), Some("run")),
            (Some("Widget"), Some("helper")),
            (None, Some("free")),
        ]
    );
}
