//! Shared test helpers: print-with-trivia plus the round-trip
//! check `parse(print(ast)) == ast` modulo spans/ids (equality
//! already ignores ids; spans are zeroed by the visitor below)
//! and idempotence `print(parse(print(x))) == print(x)`.

use ash_asc_parser::ast::{
    ClassDef, Expr, FunctionDef, FunctionSig, Import, InterfaceDef, InterfaceMember, MetaData,
    Package, Param, Program, Selector, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_asc_parser::lexer::Span;
use ash_asc_parser::parser::parse_with_trivia;
use ash_asc_parser::visit::visit_mut::VisitMut;
use ash_asc_parser::visit::visit_mut::walk_class_def_mut;
use ash_asc_parser::visit::visit_mut::walk_expr_mut;
use ash_asc_parser::visit::visit_mut::walk_function_def_mut;
use ash_asc_parser::visit::visit_mut::walk_function_sig_mut;
use ash_asc_parser::visit::visit_mut::walk_interface_def_mut;
use ash_asc_parser::visit::visit_mut::walk_interface_member_mut;
use ash_asc_parser::visit::visit_mut::walk_package_mut;
use ash_asc_parser::visit::visit_mut::walk_param_mut;
use ash_asc_parser::visit::visit_mut::walk_program_mut;
use ash_asc_parser::visit::visit_mut::walk_selector_mut;
use ash_asc_parser::visit::visit_mut::walk_stmt_mut;
use ash_asc_parser::visit::visit_mut::walk_type_ref_mut;
use ash_asc_parser::visit::visit_mut::walk_var_binding_mut;
use ash_asc_parser::visit::visit_mut::walk_var_def_mut;
use ash_asc_parser::visit::visit_mut::walk_xml_doc_mut;
use ash_print::as3::{PrintOptions, print_program_with_trivia};

struct ZeroSpans;

fn zero(span: &mut Span) {
    *span = Span::ZERO;
}

fn zero_opt(span: &mut Option<Span>) {
    if let Some(span) = span {
        *span = Span::ZERO;
    }
}

impl VisitMut for ZeroSpans {
    fn visit_program(&mut self, node: &mut Program) {
        zero(&mut node.span);
        walk_program_mut(self, node);
    }

    fn visit_package(&mut self, node: &mut Package) {
        zero(&mut node.span);
        walk_package_mut(self, node);
    }

    fn visit_import(&mut self, node: &mut Import) {
        zero(&mut node.span);
        zero_opt(&mut node.last_dot);
    }

    fn visit_stmt(&mut self, node: &mut Stmt) {
        match &mut node.kind {
            StmtKind::Return { span, .. }
            | StmtKind::Break { span, .. }
            | StmtKind::Continue { span, .. }
            | StmtKind::UseNamespace { span, .. }
            | StmtKind::SuperCall { span, .. } => zero(span),
            StmtKind::NamespaceDef {
                span, name_span, ..
            } => {
                zero(span);
                zero_opt(name_span);
            }
            _ => {}
        }
        walk_stmt_mut(self, node);
    }

    fn visit_expr(&mut self, node: &mut Expr) {
        zero(&mut node.span);
        if let ash_asc_parser::ast::ExprKind::Member { selector, .. } = &mut node.kind {
            zero(&mut selector.span);
        }
        walk_expr_mut(self, node);
    }

    fn visit_selector(&mut self, node: &mut Selector) {
        zero(&mut node.span);
        walk_selector_mut(self, node);
    }

    fn visit_class_def(&mut self, node: &mut ClassDef) {
        zero(&mut node.span);
        zero_opt(&mut node.name_span);
        walk_class_def_mut(self, node);
    }

    fn visit_interface_def(&mut self, node: &mut InterfaceDef) {
        zero(&mut node.span);
        zero_opt(&mut node.name_span);
        walk_interface_def_mut(self, node);
    }

    fn visit_interface_member(&mut self, node: &mut InterfaceMember) {
        if let InterfaceMember::Method { name_span, .. } = node {
            zero_opt(name_span);
        }
        walk_interface_member_mut(self, node);
    }

    fn visit_function_def(&mut self, node: &mut FunctionDef) {
        zero(&mut node.span);
        zero_opt(&mut node.name_span);
        zero_opt(&mut node.close_span);
        walk_function_def_mut(self, node);
    }

    fn visit_function_sig(&mut self, node: &mut FunctionSig) {
        zero_opt(&mut node.no_return_span);
        walk_function_sig_mut(self, node);
    }

    fn visit_param(&mut self, node: &mut Param) {
        zero(&mut node.span);
        walk_param_mut(self, node);
    }

    fn visit_var_def(&mut self, node: &mut VarDef) {
        zero(&mut node.span);
        walk_var_def_mut(self, node);
    }

    fn visit_var_binding(&mut self, node: &mut VarBinding) {
        zero(&mut node.span);
        walk_var_binding_mut(self, node);
    }

    fn visit_type_ref(&mut self, node: &mut TypeRef) {
        zero(&mut node.span);
        walk_type_ref_mut(self, node);
    }

    fn visit_meta_data(&mut self, node: &mut MetaData) {
        zero(&mut node.span);
    }

    fn visit_xml_doc(&mut self, node: &mut ash_ast::xml::XmlDoc<Box<Expr>>) {
        node.span = ash_ast::xml::XmlRange::ZERO;
        zero_xml(&mut node.root);
        walk_xml_doc_mut(self, node);
    }
}

fn zero_xml(node: &mut ash_ast::xml::XmlNode<Box<Expr>>) {
    use ash_ast::xml::XmlNode;
    match node {
        XmlNode::Element(element) => {
            element.span = ash_ast::xml::XmlRange::ZERO;
            for attr in &mut element.attrs {
                attr.span = ash_ast::xml::XmlRange::ZERO;
            }
            for child in &mut element.children {
                zero_xml(child);
            }
        }
        XmlNode::Fragment(fragment) => {
            fragment.span = ash_ast::xml::XmlRange::ZERO;
            for child in &mut fragment.children {
                zero_xml(child);
            }
        }
        XmlNode::Text { span, .. }
        | XmlNode::CData { span, .. }
        | XmlNode::Comment { span, .. }
        | XmlNode::Pi { span, .. }
        | XmlNode::Decl { span, .. }
        | XmlNode::Raw { span, .. } => {
            *span = ash_ast::xml::XmlRange::ZERO;
        }
        XmlNode::Hole(_) => {}
    }
}

/// The same tree with every span zeroed (ids already compare
/// equal by AST `PartialEq`).
#[must_use]
pub fn normalized(program: &Program) -> Program {
    let mut clone = program.clone();
    ZeroSpans.visit_program(&mut clone);
    clone
}

fn debug_diff(left: &str, right: &str) -> String {
    let at = left
        .bytes()
        .zip(right.bytes())
        .position(|(a, b)| a != b)
        .unwrap_or(left.len().min(right.len()));
    let lo = at.saturating_sub(200);
    let hi = (at + 300).min(left.len());
    let hi_r = (at + 300).min(right.len());
    format!(
        "first debug diff at byte {at}\n--- original ---\n{}\n--- reparsed ---\n{}",
        &left[lo..hi],
        &right[lo..hi_r]
    )
}

/// Print `src` (which must parse) with trivia under `options`.
#[must_use]
pub fn print_with(src: &str, options: &PrintOptions) -> String {
    let (program, trivia) =
        parse_with_trivia(src).unwrap_or_else(|e| panic!("fixture does not parse: {e}\n{src}"));
    print_program_with_trivia(&program, &trivia, options)
}

/// Print `src` under the default options.
#[must_use]
pub fn print_default(src: &str) -> String {
    print_with(src, &PrintOptions::default())
}

/// The round-trip + idempotence check. `Ok(printed)` on success,
/// `Err(report)` describing the first break on failure.
pub fn check(src: &str, options: &PrintOptions) -> Result<String, String> {
    let (program, trivia) = parse_with_trivia(src).map_err(|e| format!("parse refused: {e}"))?;
    let printed = print_program_with_trivia(&program, &trivia, options);
    let (reparsed, retrivia) = parse_with_trivia(&printed)
        .map_err(|e| format!("reparse refused: {e}\n--- printed ---\n{printed}"))?;
    let (want, got) = (normalized(&program), normalized(&reparsed));
    if want != got {
        return Err(format!(
            "shape differs\n--- source ---\n{src}\n--- printed ---\n{printed}\n{}",
            debug_diff(&format!("{want:?}"), &format!("{got:?}"))
        ));
    }
    let reprinted = print_program_with_trivia(&reparsed, &retrivia, options);
    if reprinted != printed {
        return Err(format!(
            "not idempotent\n--- source ---\n{src}\n--- printed ---\n{printed}\n--- reprinted ---\n{reprinted}"
        ));
    }
    Ok(printed)
}

/// Assert the full round-trip + idempotence property for `src`.
pub fn assert_roundtrip(src: &str) {
    if let Err(report) = check(src, &PrintOptions::default()) {
        panic!("round-trip failed:\n{report}");
    }
}

/// Assert the property under non-default options.
pub fn assert_roundtrip_with(src: &str, options: &PrintOptions) {
    if let Err(report) = check(src, options) {
        panic!("round-trip failed:\n{report}");
    }
}

/// Assert the exact printed text under the default options.
pub fn assert_prints(src: &str, expected: &str) {
    assert_eq!(print_default(src), expected, "source:\n{src}");
}
