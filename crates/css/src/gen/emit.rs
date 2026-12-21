//! AST emitter shared by the four templates: builders assemble
//! `ash-ast` trees and render once through `ash-print` at
//! [`Gen::finish`].
//!
//! Print options reproduce the Velocity templates' broad shape
//! (brace on its own line, unindented package contents, no space
//! after the type colon — `var x:String`,
//! `init(fbs:IFlexModuleFactory):void`) with an effectively
//! unbounded line width: the old genco emitter never wrapped a
//! logical template line, and [`LineMapping`] generation lines
//! depend on one printed line per mapped statement. Blank lines
//! and other template trivia the AST printer does not synthesize
//! are formatting-only losses (recorded per snapshot rebless).
//!
//! `embedText` line mappings ride sentinel comment statements
//! inserted before each mapped statement; at finish the sentinels
//! are stripped and each mapping's `gen_line` is the mapped
//! statement's 1-based line in the final text.
//!
//! Dynamic values (`StylePropIr.value` carrier text) are parsed
//! to expression ASTs; a fragment that does not parse rides
//! verbatim as a raw-text leaf.

use ash_ast::as3::Span;
use ash_ast::as3::ast::{
    AssignOp, Attrs, Expr, ExprKind, MetaData, Param, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

/// Print options for generated CSS units (see module docs).
pub(crate) fn print_options() -> PrintOptions {
    PrintOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        max_width: 1_000_000,
        ..PrintOptions::default()
    }
}

/// One `embedText` line mapping (`VelocityUtil.mapLines` parity).
#[derive(Clone, Debug)]
pub struct LineMapping {
    pub css_line: u32,
    pub gen_line: u32,
    pub compile_only: bool,
}

/// Emitter output: generated ActionScript plus its line mappings.
#[derive(Clone, Debug, Default)]
pub struct EmitOutput {
    pub code: String,
    pub mappings: Vec<LineMapping>,
}

/// Generation options: `advanced` selects the Flex 4 vs Flex 3 path (mirrors
/// `StyleModule.advanced`, set from the compatibility version in
/// `CssCompiler`), `allow_duplicate_default_style_declarations` mirrors the
/// `mxmlConfiguration` flag, `module_name` is the generated class name.
#[derive(Clone, Debug)]
pub struct CodegenOptions {
    pub advanced: bool,
    pub allow_duplicate_default_style_declarations: bool,
    pub module_name: String,
}

impl Default for CodegenOptions {
    fn default() -> Self {
        Self {
            advanced: true,
            module_name: "GeneratedStyleModule".to_string(),
            allow_duplicate_default_style_declarations: false,
        }
    }
}

/// Mapping-sentinel collector + finisher for one generated unit.
#[derive(Default)]
pub(crate) struct Gen {
    marks: Vec<(String, u32)>,
}

impl Gen {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn sentinel(&mut self, css_line: u32) -> String {
        let text = format!("// __cssgen_map_{}", self.marks.len());
        self.marks.push((text.clone(), css_line));
        text
    }

    /// Push `stmt` preceded by its mapping sentinel (statement lists).
    pub(crate) fn mark(&mut self, stmts: &mut Vec<Stmt>, stmt: Stmt, css_line: u32) {
        if css_line > 0 {
            let text = self.sentinel(css_line);
            stmts.push(comment_stmt(&text));
        }
        stmts.push(stmt);
    }

    /// Push a mapped package import preceded by its sentinel item.
    pub(crate) fn mark_import(
        &mut self,
        items: &mut Vec<ash_ast::as3::ast::PackageItem>,
        path: &str,
        css_line: u32,
    ) {
        if css_line > 0 {
            let text = self.sentinel(css_line);
            items.push(ash_ast::as3::ast::PackageItem::Stmt(Box::new(
                comment_stmt(&text),
            )));
        }
        items.push(ash_ast::as3::ast::PackageItem::Import(
            ash_ast::as3::ast::Import::new(ash_ast::as3::ast::ImportPath::parse(path)),
        ));
    }

    /// Render the program, strip sentinels, resolve line mappings.
    pub(crate) fn finish(self, program: &ash_ast::as3::ast::Program) -> EmitOutput {
        let text = print_program(program, &print_options());
        let mut kept: Vec<&str> = Vec::new();
        let mut mappings: Vec<LineMapping> = Vec::new();
        for line in text.lines() {
            if let Some((_, css_line)) = self
                .marks
                .iter()
                .find(|(mark, _)| line.trim() == mark.as_str())
            {
                mappings.push(LineMapping {
                    css_line: *css_line,
                    gen_line: u32::try_from(kept.len() + 1).unwrap_or(u32::MAX),
                    compile_only: false,
                });
            } else {
                kept.push(line);
            }
        }
        let mut code = kept.join("\n");
        if !code.is_empty() {
            code.push('\n');
        }
        EmitOutput { code, mappings }
    }
}

// ---------------------------------------------------------------------
// Fragment builders for the template statement shapes.
// ---------------------------------------------------------------------

#[must_use]
pub(crate) fn ident(name: &str) -> Expr {
    Expr::ident(Symbol::intern(name))
}

#[must_use]
pub(crate) fn member(base: Expr, name: &str) -> Expr {
    Expr::member_name(base, Symbol::intern(name))
}

#[must_use]
pub(crate) fn dotted(text: &str) -> Expr {
    Expr::dotted(text)
}

#[must_use]
pub(crate) fn expr_stmt(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Expr(expr))
}

#[must_use]
pub(crate) fn call_stmt(callee: Expr, args: Vec<Expr>) -> Stmt {
    expr_stmt(Expr::call(callee, args))
}

#[must_use]
pub(crate) fn assign(target: Expr, value: Expr) -> Stmt {
    expr_stmt(Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(target),
        value: Box::new(value),
    }))
}

/// `effects = style.mx_internal::effects = [];` (chained reset).
#[must_use]
pub(crate) fn assign_effects_empty() -> Stmt {
    let reset = Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(Expr::member_qualified(
            ident("style"),
            "mx_internal",
            "effects",
        )),
        value: Box::new(Expr::spanless(ExprKind::Array(Vec::new()))),
    });
    expr_stmt(Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(ident("effects")),
        value: Box::new(reset),
    }))
}

/// Bare `var` definition over one binding (attrs/metadata empty).
#[must_use]
pub(crate) fn var_def(name: &str, ty: Option<&str>, init: Option<Expr>) -> VarDef {
    VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern(name))
                .with_type(ty.map(TypeRef::from_printed_spanless))
                .with_init(init),
        ],
    )
}

/// `var name[: ty] [= init];` with optional attr words / metadata.
#[must_use]
pub(crate) fn var_stmt(
    name: &str,
    ty: Option<&str>,
    init: Option<Expr>,
    attrs: &[&str],
    metadata: Vec<MetaData>,
) -> Stmt {
    Stmt::new(StmtKind::Var(
        var_def(name, ty, init)
            .with_attrs(Attrs::from_strs(attrs))
            .with_metadata(metadata),
    ))
}

/// `if (cond) { body }` (braced branch).
#[must_use]
pub(crate) fn if_block(cond: Expr, body: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::If {
        cond,
        then_branch: Box::new(Stmt::new(StmtKind::Block(body))),
        else_branch: None,
    })
}

/// `if (cond) stmt` (bare branch, template shape).
#[must_use]
pub(crate) fn if_stmt(cond: Expr, then: Stmt) -> Stmt {
    Stmt::new(StmtKind::If {
        cond,
        then_branch: Box::new(then),
        else_branch: None,
    })
}

#[must_use]
pub(crate) fn block(stmts: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::Block(stmts))
}

/// `// text` comment statement (`text` without the slashes).
#[must_use]
pub(crate) fn line_comment(text: &str) -> Stmt {
    comment_stmt(&format!("// {text}"))
}

/// Verbatim comment statement (full comment text).
#[must_use]
pub(crate) fn comment_stmt(text: &str) -> Stmt {
    Stmt::new(StmtKind::Comment(text.to_string()))
}

/// The templates' `/** @private */` doc block.
#[must_use]
pub(crate) fn doc_private() -> Stmt {
    comment_stmt("/**\n     * @private\n     */")
}

/// Parse a carrier AS expression fragment to an AST leaf; fragments
/// that do not parse ride verbatim (raw-text).
#[must_use]
pub(crate) fn value_expr(text: &str) -> Expr {
    let src = format!("var __cssgen_v = {text};");
    if let Ok(program) = ash_asc_parser::parser::parse(&src)
        && program.statements.len() == 1
        && let Some(StmtKind::Var(def)) = program.statements.first().map(|s| &s.kind)
        && let [binding] = def.bindings.as_slice()
        && let Some(init) = &binding.init
    {
        return init.clone();
    }
    Expr::spanless(ExprKind::RawText(text.to_string()))
}

/// Function-definition statement (named, optional return type).
#[must_use]
pub(crate) fn fn_stmt(
    name: &str,
    params: Vec<Param>,
    return_ty: Option<&str>,
    attrs: &[&str],
    metadata: Vec<MetaData>,
    body: Vec<Stmt>,
) -> Stmt {
    use ash_ast::as3::ast::FunctionDef;
    use ash_ast::as3::ast::FunctionSig;
    let def = FunctionDef::new(
        Some(Symbol::intern(name)),
        FunctionSig::new(params, return_ty.map(TypeRef::from_printed_spanless)),
    )
    .with_attrs(Attrs::from_strs(attrs))
    .with_metadata(metadata)
    .with_body(body);
    Stmt::new(StmtKind::Function(def))
}

/// Binary expression.
#[must_use]
pub(crate) fn bin_op(op: ash_ast::as3::ast::BinOp, left: Expr, right: Expr) -> Expr {
    Expr::spanless(ExprKind::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

/// `new Callee(args)`.
#[must_use]
pub(crate) fn new_call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::spanless(ExprKind::New {
        callee: Box::new(callee),
        args,
    })
}

/// Computed member `base[idx]`.
#[must_use]
pub(crate) fn index_expr(base: Expr, idx: Expr) -> Expr {
    Expr::spanless(ExprKind::Member {
        base: Box::new(base),
        selector: ash_ast::as3::ast::Selector::spanless(ash_ast::as3::ast::SelectorKind::Computed(
            Box::new(idx),
        )),
    })
}

#[must_use]
pub(crate) fn ret(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Return {
        expr: Some(expr),
        span: Span::ZERO,
    })
}
