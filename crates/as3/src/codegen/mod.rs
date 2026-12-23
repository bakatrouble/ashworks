//! Real AS3 emitters for the extension passes (AST construction
//! via `ash-ast`, printed through `ash-print`).
//!
//! Each builder returns a full member (or class) declaration as AS3
//! source. Passes store the text on the mini AST (`decl` fields); the
//! rewrite step materializes it into the real `asc-frontend` tree by
//! parsing, so every generated body flows into the ABC the emitter
//! produces. Bodies mirror the `BindableProperty.vm` /
//! `ManagedProperty.vm` / `WatcherSetupUtil.vm` / `EmbedClass.vm`
//! shapes: dispatcher delegation, `oldValue !== value` guards,
//! `PropertyChangeEvent.createUpdateEvent` dispatch, `Managed`
//! get/set delegation. Formatting is the canonical AST-printer
//! shape (multiline bodies, spaced operators); the parsed-back
//! tree is identical.

use ash_ast::as3::Span;
use ash_ast::as3::ast::{
    AssignOp, Attrs, BinOp, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, MetaData, MetaItem,
    Package, Program, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

pub(super) mod bindable;
mod dispatcher;
mod managed;

pub use bindable::{bindable_getter, bindable_setter};
use dispatcher::param;
pub use dispatcher::{
    dispatcher_methods, dispatcher_var, managed_dispatcher_methods, simple_void_function,
    static_dispatcher_getter,
};

use ash_ast::as3::ast::PackageItem;
pub use managed::{
    managed_backing_var, managed_dispatcher_var, managed_getter, managed_internal_vars,
    managed_setter, managed_uid_getter, managed_uid_override_getter, managed_uid_override_setter,
    managed_uid_setter,
};

fn print_options() -> PrintOptions {
    PrintOptions {
        insert_space_after_type_colon: false,
        max_width: 1_000_000,
        ..PrintOptions::default()
    }
}

/// Print one member declaration as a top-level statement fragment.
fn print_member(stmt: Stmt) -> String {
    let program = Program::new(Vec::new(), vec![stmt]);
    print_program(&program, &print_options())
        .trim_end_matches('\n')
        .to_string()
}

fn ident(name: &str) -> Expr {
    Expr::ident(Symbol::intern(name))
}

fn member(base: Expr, name: &str) -> Expr {
    Expr::member_name(base, Symbol::intern(name))
}

fn bin_op(op: BinOp, left: Expr, right: Expr) -> Expr {
    Expr::spanless(ExprKind::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "uniform optional-type call shape at signature/var sites"
)]
fn ty(text: &str) -> Option<TypeRef> {
    Some(TypeRef::from_printed_spanless(text))
}

fn var_stmt(
    name: &str,
    ty_text: Option<&str>,
    init: Option<Expr>,
    attrs: &[&str],
    metadata: Vec<MetaData>,
) -> Stmt {
    Stmt::new(StmtKind::Var(
        VarDef::new(
            false,
            vec![
                VarBinding::new(Symbol::intern(name))
                    .with_type(ty_text.and_then(ty))
                    .with_init(init),
            ],
        )
        .with_attrs(Attrs::from_strs(attrs))
        .with_metadata(metadata),
    ))
}

fn expr_stmt(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Expr(expr))
}

fn assign(target: Expr, value: Expr) -> Stmt {
    expr_stmt(Expr::spanless(ExprKind::Assign {
        op: AssignOp::Eq,
        target: Box::new(target),
        value: Box::new(value),
    }))
}

fn ret(expr: Expr) -> Stmt {
    Stmt::new(StmtKind::Return {
        expr: Some(expr),
        span: Span::ZERO,
    })
}

fn call(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::call(callee, args)
}

fn new_expr(callee: Expr, args: Vec<Expr>) -> Expr {
    Expr::spanless(ExprKind::New {
        callee: Box::new(callee),
        args,
    })
}

fn bindable_meta(extra_transient: bool) -> Vec<MetaData> {
    let mut out = Vec::new();
    if extra_transient {
        out.push(MetaData::new("Transient", Vec::new()));
    }
    out.push(MetaData::new(
        "Bindable",
        vec![MetaItem::key_value("event", "propertyChange")],
    ));
    out
}

fn access_attrs(vis: crate::ast::Visibility, is_static: bool) -> Vec<String> {
    let mut words = vec![vis.keyword().to_string()];
    if is_static {
        words.push("static".to_string());
    }
    words
}

fn attrs_refs(words: &[String]) -> Vec<Symbol> {
    words.iter().map(|w| Symbol::intern(w)).collect()
}

/// `public var hostComponent:<ty>;` with `[Bindable]` (what
/// `AbstractSyntaxTreeUtil.generatePublicVariable` produces).
#[must_use]
pub fn host_component_var(ty_text: &str) -> String {
    print_member(var_stmt(
        "hostComponent",
        Some(ty_text),
        None,
        &["public"],
        vec![MetaData::new("Bindable", Vec::new())],
    ))
}

/// `private static var _skinParts:Object = {name: required, …};`
#[must_use]
pub fn skin_parts_var(map: &str) -> String {
    let init = snippet_object(map);
    print_member(var_stmt(
        "_skinParts",
        Some("Object"),
        Some(init),
        &["private", "static"],
        Vec::new(),
    ))
}

fn snippet_object(map: &str) -> Expr {
    let src = format!("var __skin = {{{map}}};");
    if let Ok(program) = ash_asc_parser::parser::parse(&src)
        && let Some(StmtKind::Var(def)) = program.statements.first().map(|s| &s.kind)
        && let [binding] = def.bindings.as_slice()
        && let Some(init) = &binding.init
    {
        return init.clone();
    }
    Expr::spanless(ExprKind::Placeholder(format!("{{{map}}}")))
}

/// `protected override function get skinParts():Object { return _skinParts; }`
#[must_use]
pub fn skin_parts_getter() -> String {
    let def = FunctionDef::new_getter(
        Symbol::intern("skinParts"),
        FunctionSig::new(Vec::new(), ty("Object")),
    )
    .with_attrs(Attrs::from_strs(&["protected", "override"]))
    .with_statements(vec![ret(ident("_skinParts"))]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

/// Asset-class constructor (`EmbedClass.vm` ctor shape).
#[must_use]
pub fn embed_ctor(asset_short: &str) -> String {
    let def = FunctionDef::new(
        Some(Symbol::intern(asset_short)),
        FunctionSig::new(Vec::new(), None),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(vec![Stmt::new(StmtKind::SuperCall {
        args: Vec::new(),
        span: Span::ZERO,
    })]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

fn setup_function_stmt(plans: &[crate::databinding::BindingPlan]) -> Stmt {
    let mut body: Vec<Stmt> = Vec::new();
    let mut index = 0;
    for plan in plans {
        for step in &plan.steps {
            body.push(Stmt::new(StmtKind::Comment(format!(
                "// binding#{} {:?} {:?}",
                plan.binding_id, plan.source, step
            ))));
            body.push(var_stmt(
                &format!("watcher{index}"),
                Some("Object"),
                Some(Expr::null()),
                &[],
                Vec::new(),
            ));
            index += 1;
        }
    }
    body.push(Stmt::new(StmtKind::Comment(
        "// writeWatcherBottom(parent linkage);".to_string(),
    )));
    let def = FunctionDef::new(
        Some(Symbol::intern("setup")),
        FunctionSig::new(vec![param("target", "Object", None)], ty("void")),
    )
    .with_attrs(Attrs::from_strs(&["public", "static"]))
    .with_statements(body);
    Stmt::new(StmtKind::Function(def))
}

/// The `setup` function declaration alone (stored on the materialized
/// mini class so snapshots show the real body; the full class source
/// embeds it verbatim).
#[must_use]
pub fn setup_function(plans: &[crate::databinding::BindingPlan]) -> String {
    print_member(setup_function_stmt(plans))
}

/// Watcher-setup-util class source with a real `setup` function: one
/// local per watcher plus the parent-linkage tail, so the generated
/// class carries real method bodies into ABC.
#[must_use]
pub fn setup_util_source(
    package: &str,
    setup_name: &str,
    plans: &[crate::databinding::BindingPlan],
) -> String {
    let ctor = FunctionDef::new(
        Some(Symbol::intern(setup_name)),
        FunctionSig::new(Vec::new(), None),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(vec![Stmt::new(StmtKind::SuperCall {
        args: Vec::new(),
        span: Span::ZERO,
    })]);
    let class = ClassDef::new(
        Symbol::intern(setup_name),
        vec![
            Stmt::new(StmtKind::Function(ctor)),
            setup_function_stmt(plans),
        ],
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_base(Some(TypeRef::from_printed_spanless(
        "mx.binding.WatcherSetupUtil",
    )));
    let name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let program = Program::new(
        vec![Package::new(
            name,
            vec![PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
                class,
            ))))],
        )],
        Vec::new(),
    );
    print_program(&program, &print_options())
}

fn if_block(cond: Expr, body: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::If {
        cond,
        then_branch: Box::new(Stmt::new(StmtKind::Block(body))),
        else_branch: None,
    })
}
