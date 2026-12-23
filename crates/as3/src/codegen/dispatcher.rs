//! `IEventDispatcher` delegation declarations (Bindable/Managed).

use super::{call, expr_stmt, ident, member, new_expr, print_member, ret, ty};
use ash_ast::as3::ast::{
    Attrs, Expr, ExprKind, FunctionDef, FunctionSig, Param, Stmt, StmtKind, TypeRef, VarBinding,
    VarDef,
};
use ash_ids::Symbol;

/// `private [static] var _bindingEventDispatcher:… = new EventDispatcher(…);`
/// (`BindableProperty.vm`: instance casts `this`, static is bare.)
#[must_use]
pub fn dispatcher_var(is_static: bool) -> String {
    let (name, attrs, arg): (&str, Vec<Symbol>, Option<Expr>) = if is_static {
        (
            "_staticBindingEventDispatcher",
            vec![Symbol::intern("private"), Symbol::intern("static")],
            None,
        )
    } else {
        (
            "_bindingEventDispatcher",
            vec![Symbol::intern("private")],
            Some(Expr::spanless(ExprKind::As {
                value: Box::new(Expr::spanless(ExprKind::This)),
                ty: TypeRef::from_printed_spanless("flash.events.IEventDispatcher"),
            })),
        )
    };
    let def = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern(name))
                .with_type(ty("flash.events.EventDispatcher"))
                .with_init(Some(new_expr(
                    Expr::dotted("flash.events.EventDispatcher"),
                    arg.into_iter().collect(),
                ))),
        ],
    )
    .with_attrs(Attrs::from_words(attrs));
    print_member(Stmt::new(StmtKind::Var(def)))
}

/// `public static function get staticEventDispatcher():IEventDispatcher`
#[must_use]
pub fn static_dispatcher_getter() -> String {
    let def = FunctionDef::new_getter(
        Symbol::intern("staticEventDispatcher"),
        FunctionSig::new(Vec::new(), ty("IEventDispatcher")),
    )
    .with_attrs(Attrs::from_strs(&["public", "static"]))
    .with_statements(vec![ret(ident("_staticBindingEventDispatcher"))]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

fn dispatcher_target(is_static: bool) -> &'static str {
    if is_static {
        "staticEventDispatcher"
    } else {
        "_bindingEventDispatcher"
    }
}

/// The five `IEventDispatcher` delegating methods with real bodies.
/// Void delegations are plain statements (template shape), Boolean
/// ones return the delegated result.
#[must_use]
pub fn dispatcher_methods(is_static: bool) -> Vec<String> {
    dispatcher_methods_for(dispatcher_target(is_static))
}

/// Managed variant: delegations target `_eventDispatcher`
/// (`ManagedProperty.vm`), not `_bindingEventDispatcher`.
#[must_use]
pub fn managed_dispatcher_methods() -> Vec<String> {
    dispatcher_methods_for("_eventDispatcher")
}

pub(super) fn param(name: &str, ty_text: &str, default: Option<Expr>) -> Param {
    Param::new(Symbol::intern(name))
        .with_type(ty(ty_text))
        .with_default(default)
}

fn dispatcher_methods_for(target: &str) -> Vec<String> {
    let delegate = |method: &str, args: Vec<Expr>| call(member(ident(target), method), args);
    let plain = |name: &str, params: Vec<Param>, method: &str, args: Vec<Expr>| {
        let def = FunctionDef::new(
            Some(Symbol::intern(name)),
            FunctionSig::new(params, ty("void")),
        )
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_statements(vec![expr_stmt(delegate(method, args))]);
        print_member(Stmt::new(StmtKind::Function(def)))
    };
    let valued = |name: &str, params: Vec<Param>, ret_ty: &str, method: &str, args: Vec<Expr>| {
        let def = FunctionDef::new(
            Some(Symbol::intern(name)),
            FunctionSig::new(params, ty(ret_ty)),
        )
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_statements(vec![ret(delegate(method, args))]);
        print_member(Stmt::new(StmtKind::Function(def)))
    };
    vec![
        plain(
            "addEventListener",
            vec![
                param("type", "String", None),
                param("listener", "Function", None),
                param("useCapture", "Boolean", Some(Expr::boolean(false))),
                param("priority", "int", Some(Expr::number("0"))),
                param("useWeakReference", "Boolean", Some(Expr::boolean(false))),
            ],
            "addEventListener",
            vec![
                ident("type"),
                ident("listener"),
                ident("useCapture"),
                ident("priority"),
                ident("useWeakReference"),
            ],
        ),
        valued(
            "dispatchEvent",
            vec![param("event", "flash.events.Event", None)],
            "Boolean",
            "dispatchEvent",
            vec![ident("event")],
        ),
        valued(
            "hasEventListener",
            vec![param("type", "String", None)],
            "Boolean",
            "hasEventListener",
            vec![ident("type")],
        ),
        plain(
            "removeEventListener",
            vec![
                param("type", "String", None),
                param("listener", "Function", None),
                param("useCapture", "Boolean", Some(Expr::boolean(false))),
            ],
            "removeEventListener",
            vec![ident("type"), ident("listener"), ident("useCapture")],
        ),
        valued(
            "willTrigger",
            vec![param("type", "String", None)],
            "Boolean",
            "willTrigger",
            vec![ident("type")],
        ),
    ]
}

/// Fallback `public function {name}():void { {body} }` declaration
/// (dispatcher delegations when the generated set lacks the name).
#[must_use]
pub fn simple_void_function(name: &str, body_text: &str) -> String {
    let body = match ash_asc_parser::parser::parse(body_text) {
        Ok(program) if !program.statements.is_empty() => program.statements,
        _ => vec![Stmt::new(StmtKind::Placeholder(
            body_text.trim_end_matches(';').to_string(),
        ))],
    };
    let def = FunctionDef::new(
        Some(Symbol::intern(name)),
        FunctionSig::new(Vec::new(), ty("void")),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(body);
    print_member(Stmt::new(StmtKind::Function(def)))
}
