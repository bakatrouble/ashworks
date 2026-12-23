//! Shared AST rendering for the generated compilation units:
//! every loader/factory/FlexInit/styles/watcher/bundle emitter
//! builds `ash-ast` trees and renders once through here.
//!
//! Options reproduce the reference templates' broad shape (brace
//! on its own line, unindented package contents, no space after
//! the type colon — `var x:String`, `init(fbs:IFlexModuleFactory)`)
//! with an effectively unbounded width (the genco emitter never
//! wrapped a logical line); remaining whitespace differences are
//! formatting-only.

use ash_ast::as3::Span;
use ash_ast::as3::ast::Selector;
use ash_ast::as3::ast::SelectorKind;
use ash_ast::as3::ast::{
    AssignOp, Attrs, BinOp, Catch, ClassDef, Expr, ExprKind, ForInBinding, ForInit, FunctionDef,
    FunctionSig, Import, ImportPath, MetaData, MetaItem, Package, PackageItem, Param, Program,
    Stmt, StmtKind, TypeRef, UnOp, VarBinding, VarDef,
};
use ash_ids::Symbol;

/// Formatting options for generated units (see module docs).
pub(crate) fn print_options() -> ash_print::as3::PrintOptions {
    ash_print::as3::PrintOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        max_width: 1_000_000,
        ..ash_print::as3::PrintOptions::default()
    }
}

/// Render a whole generated compilation unit.
#[must_use]
pub fn render_program(program: &Program) -> String {
    ash_print::as3::print_program(program, &print_options())
}

/// One package wrapping `items` (imports first, then statements).
#[must_use]
pub fn package_program(package: Option<&str>, imports: &[String], stmts: Vec<Stmt>) -> Program {
    let mut items: Vec<PackageItem> = imports
        .iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    items.extend(stmts.into_iter().map(|s| PackageItem::Stmt(Box::new(s))));
    let name = package.filter(|p| !p.is_empty()).map(Symbol::intern);
    Program::new(vec![Package::new(name, items)], Vec::new())
}

#[must_use]
pub fn ident(name: &str) -> Expr {
    Expr::ident(Symbol::intern(name))
}

#[must_use]
pub fn member(base: Expr, name: &str) -> Expr {
    Expr::member_name(base, Symbol::intern(name))
}

#[must_use]
pub fn dotted(text: &str) -> Expr {
    Expr::dotted(text)
}

#[must_use]
pub fn quoted(value: &str) -> Expr {
    Expr::string(value.to_string())
}

#[must_use]
pub fn index_expr(base: Expr, idx: Expr) -> Expr {
    Expr::spanless(ExprKind::Member {
        base: Box::new(base),
        selector: Selector::spanless(SelectorKind::Computed(Box::new(idx))),
    })
}

#[must_use]
pub fn new_call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::spanless(ExprKind::New {
        callee: Box::new(callee),
        args,
    })
}

#[must_use]
pub fn bin_op(op: BinOp, left: Expr, right: Expr) -> Expr {
    Expr::spanless(ExprKind::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

#[must_use]
pub fn not_expr(expr: Expr) -> Expr {
    Expr::spanless(ExprKind::Unary {
        op: UnOp::Not,
        operand: Box::new(expr),
    })
}

#[must_use]
pub fn expr_stmt(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Expr(expr))
}

#[must_use]
pub fn call_stmt(callee: Expr, args: Vec<Expr>) -> Stmt {
    expr_stmt(Expr::call(callee, args))
}

#[must_use]
pub fn assign(target: Expr, value: Expr) -> Stmt {
    expr_stmt(Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(target),
        value: Box::new(value),
    }))
}

#[must_use]
pub fn assign_expr(target: Expr, value: Expr) -> Expr {
    Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(target),
        value: Box::new(value),
    })
}

#[must_use]
pub fn ret(expr: Option<Expr>) -> Stmt {
    Stmt::new(StmtKind::Return {
        expr,
        span: Span::ZERO,
    })
}

#[must_use]
pub fn super_call(args: Vec<Expr>) -> Stmt {
    Stmt::new(StmtKind::SuperCall {
        args,
        span: Span::ZERO,
    })
}

#[must_use]
pub fn block(stmts: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::Block(stmts))
}

#[must_use]
pub fn if_block(cond: Expr, body: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::If {
        cond,
        then_branch: Box::new(block(body)),
        else_branch: None,
    })
}

#[must_use]
pub fn if_stmt(cond: Expr, then: Stmt) -> Stmt {
    Stmt::new(StmtKind::If {
        cond,
        then_branch: Box::new(then),
        else_branch: None,
    })
}

/// `for (init; cond; step) body` with braced body.
#[must_use]
pub fn for_stmt(
    init: Option<ForInit>,
    cond: Option<Expr>,
    step: Option<Expr>,
    body: Vec<Stmt>,
) -> Stmt {
    Stmt::new(StmtKind::For {
        init,
        cond,
        step,
        body: Box::new(block(body)),
    })
}

/// `for (var x in obj) body` / bare-binding form.
#[must_use]
pub fn for_in_stmt(binding: ForInBinding, target: Expr, each: bool, body: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::ForIn {
        each,
        binding,
        target,
        body: Box::new(block(body)),
    })
}

/// `try { try_body } catch (param) { catch_body }`.
#[must_use]
pub fn try_catch(try_body: Vec<Stmt>, param: Param, catch_body: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::Try {
        body: Box::new(block(try_body)),
        catches: vec![Catch::new(param, Box::new(block(catch_body)))],
        finally: None,
    })
}

/// `var name[: ty] [= init];` with optional attr words / metadata.
#[must_use]
pub fn var_stmt(
    name: &str,
    ty: Option<&str>,
    init: Option<Expr>,
    attrs: &[&str],
    metadata: Vec<MetaData>,
) -> Stmt {
    let binding = VarBinding::new(Symbol::intern(name))
        .with_type(ty.map(TypeRef::from_printed_spanless))
        .with_init(init);
    Stmt::new(StmtKind::Var(
        VarDef::new(false, vec![binding])
            .with_attrs(Attrs::from_strs(attrs))
            .with_metadata(metadata),
    ))
}

/// Bare `var` definition over one binding.
#[must_use]
pub fn var_def(name: &str, ty: Option<&str>, init: Option<Expr>) -> VarDef {
    VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern(name))
                .with_type(ty.map(TypeRef::from_printed_spanless))
                .with_init(init),
        ],
    )
}

/// Named function-definition statement.
#[must_use]
pub fn fn_stmt(
    name: &str,
    params: Vec<Param>,
    return_ty: Option<&str>,
    attrs: &[&str],
    metadata: Vec<MetaData>,
    body: Vec<Stmt>,
) -> Stmt {
    let def = FunctionDef::new(
        Some(Symbol::intern(name)),
        FunctionSig::new(params, return_ty.map(TypeRef::from_printed_spanless)),
    )
    .with_attrs(Attrs::from_strs(attrs))
    .with_metadata(metadata)
    .with_statements(body);
    Stmt::new(StmtKind::Function(def))
}

/// Getter-definition statement (`function get name():ty`).
#[must_use]
pub fn getter_stmt(name: &str, return_ty: Option<&str>, attrs: &[&str], body: Vec<Stmt>) -> Stmt {
    let def = FunctionDef::new_getter(
        Symbol::intern(name),
        FunctionSig::new(Vec::new(), return_ty.map(TypeRef::from_printed_spanless)),
    )
    .with_attrs(Attrs::from_strs(attrs))
    .with_statements(body);
    Stmt::new(StmtKind::Function(def))
}

/// Verbatim comment statement (full comment text).
#[must_use]
pub fn comment_stmt(text: &str) -> Stmt {
    Stmt::new(StmtKind::Comment(text.to_string()))
}

/// `// text` comment statement (`text` without the slashes).
#[must_use]
pub fn line_comment(text: &str) -> Stmt {
    comment_stmt(&format!("// {text}"))
}

/// `/** … */` doc-comment statement from bare comment lines (the
/// reference templates' literal shape; comments carry no AS3).
#[must_use]
pub fn doc_comment(lines: &[&str]) -> Stmt {
    let mut text = String::from("/**");
    for line_text in lines {
        text.push_str("\n     *  ");
        text.push_str(line_text);
    }
    text.push_str("\n     */");
    comment_stmt(&text)
}

/// Parse a carrier AS expression fragment to an AST leaf; fragments
/// that do not parse ride verbatim (raw-text).
#[must_use]
pub fn snippet_expr(text: &str) -> Expr {
    let src = format!("var __prelink_v = {text};");
    if let Ok(program) = ash_asc_parser::parser::parse(&src)
        && program.statements.len() == 1
        && let Some(StmtKind::Var(def)) = program.statements.first().map(|s| &s.kind)
        && let [binding] = def.bindings.as_slice()
        && let Some(init) = &binding.init
    {
        return init.clone();
    }
    Expr::spanless(ExprKind::Placeholder(text.to_string()))
}

/// Metadata annotation (`[id(items…)]`, spanless).
#[must_use]
pub fn metadata(id: &str, items: Vec<MetaItem>) -> MetaData {
    MetaData::new(Symbol::intern(id), items)
}

/// Class-definition statement.
#[must_use]
pub fn class_stmt(
    name: &str,
    base: Option<&str>,
    interfaces: &[&str],
    attrs: &[&str],
    metadata: Vec<MetaData>,
    members: Vec<Stmt>,
) -> Stmt {
    Stmt::new(StmtKind::Class(
        ClassDef::new(Symbol::intern(name), members)
            .with_attrs(Attrs::from_strs(attrs))
            .with_base(base.map(TypeRef::from_printed_spanless))
            .with_interfaces(
                interfaces
                    .iter()
                    .map(|i| TypeRef::from_printed_spanless(i))
                    .collect(),
            )
            .with_metadata(metadata),
    ))
}
