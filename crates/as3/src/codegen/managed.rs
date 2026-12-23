//! Managed accessor wrapper declarations (`ManagedProperty.vm`).

use super::{
    assign, bin_op, bindable_meta, call, expr_stmt, ident, if_block, member, new_expr,
    print_member, ret, ty, var_stmt,
};
use ash_ast::as3::ast::{
    Attrs, BinOp, Expr, ExprKind, FunctionDef, FunctionSig, Stmt, StmtKind, TypeRef,
};
use ash_ids::Symbol;

use super::bindable::create_update_event;
use super::dispatcher::param;

/// Managed wrapper getter (`ManagedProperty.vm`): reads the backing
/// (invoking the renamed user getter for pairs), syncs it from
/// `Managed.getProperty` — with a trailing `false` for associative
/// properties — and returns the managed value. Carries the
/// synthesized `[Bindable(event="propertyChange")]`, preceded by
/// `[Transient]` for lazy-association (transient) properties.
#[must_use]
pub fn managed_getter(
    name: &str,
    ty_text: &str,
    backing: &str,
    mode: crate::managed::ManagedMode,
    is_transient: bool,
) -> String {
    let mut args = vec![
        Expr::spanless(ExprKind::This),
        Expr::string(name.to_string()),
        ident("currentValue"),
    ];
    if mode == crate::managed::ManagedMode::Assoc {
        args.push(Expr::boolean(false));
    }
    let def = FunctionDef::new_getter(
        Symbol::intern(name),
        FunctionSig::new(Vec::new(), ty(ty_text)),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_metadata(bindable_meta(is_transient))
    .with_statements(vec![
        var_stmt(
            "currentValue",
            Some(ty_text),
            Some(member(Expr::spanless(ExprKind::This), backing)),
            &[],
            Vec::new(),
        ),
        var_stmt(
            "managedValue",
            Some(ty_text),
            Some(call(
                Expr::dotted("mx.data.utils.Managed.getProperty"),
                args,
            )),
            &[],
            Vec::new(),
        ),
        Stmt::new(StmtKind::If {
            cond: Expr::spanless(ExprKind::Binary {
                op: BinOp::BangEqEq,
                left: Box::new(ident("currentValue")),
                right: Box::new(ident("managedValue")),
            }),
            then_branch: Box::new(assign(
                member(Expr::spanless(ExprKind::This), backing),
                ident("managedValue"),
            )),
            else_branch: None,
        }),
        ret(ident("managedValue")),
    ]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

/// Managed wrapper setter (`ManagedProperty.vm`): unconditional
/// backing assignment plus the 4-arg `Managed.setProperty` call
/// (bare backing reads back through the renamed user setter).
#[must_use]
pub fn managed_setter(name: &str, ty_text: &str, backing: &str) -> String {
    let def = FunctionDef::new_setter(
        Symbol::intern(name),
        FunctionSig::new(vec![param("value", ty_text, None)], ty("void")),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(vec![
        var_stmt(
            "oldValue",
            Some(ty_text),
            Some(member(Expr::spanless(ExprKind::This), backing)),
            &[],
            Vec::new(),
        ),
        assign(
            member(Expr::spanless(ExprKind::This), backing),
            ident("value"),
        ),
        expr_stmt(call(
            Expr::dotted("mx.data.utils.Managed.setProperty"),
            vec![
                Expr::spanless(ExprKind::This),
                Expr::string(name.to_string()),
                ident("oldValue"),
                ident(backing),
            ],
        )),
    ]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

/// `private var _eventDispatcher:… = new EventDispatcher(IEventDispatcher(this));`
/// (`ManagedProperty.vm` IEventDispatcher section).
#[must_use]
pub fn managed_dispatcher_var() -> String {
    print_member(var_stmt(
        "_eventDispatcher",
        Some("flash.events.EventDispatcher"),
        Some(new_expr(
            Expr::dotted("flash.events.EventDispatcher"),
            vec![Expr::spanless(ExprKind::As {
                value: Box::new(Expr::spanless(ExprKind::This)),
                ty: TypeRef::from_printed_spanless("flash.events.IEventDispatcher"),
            })],
        )),
        &["private"],
        Vec::new(),
    ))
}

/// `private var {backing}:String;` (IManaged uid backing slot).
#[must_use]
pub fn managed_backing_var(backing: &str) -> String {
    print_member(var_stmt(
        backing,
        Some("String"),
        None,
        &["private"],
        Vec::new(),
    ))
}

fn attrs_from_text(text: &str) -> Attrs {
    Attrs::from_words(text.split_whitespace().map(Symbol::intern))
}

/// IManaged-section uid getter: lazily creates the backing value via
/// `UIDUtil.createUID()` (bare backing references). `transient`
/// marks the template's `[Transient]` (present only when the
/// backing var itself was generated, i.e. no uid accessor existed).
#[must_use]
pub fn managed_uid_getter(backing: &str, attrs: &str, transient: bool) -> String {
    let def = FunctionDef::new_getter(
        Symbol::intern("uid"),
        FunctionSig::new(Vec::new(), ty("String")),
    )
    .with_attrs(attrs_from_text(attrs))
    .with_metadata(bindable_meta(transient))
    .with_statements(vec![
        if_block(
            bin_op(BinOp::EqEq, ident(backing), Expr::null()),
            vec![assign(
                ident(backing),
                call(Expr::dotted("mx.utils.UIDUtil.createUID"), Vec::new()),
            )],
        ),
        ret(ident(backing)),
    ]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

/// IManaged-section uid setter: guarded assignment plus unguarded
/// `PropertyChangeEvent.createUpdateEvent` dispatch on `this`.
#[must_use]
pub fn managed_uid_setter(backing: &str, attrs: &str) -> String {
    let def = FunctionDef::new_setter(
        Symbol::intern("uid"),
        FunctionSig::new(vec![param("value", "String", None)], ty("void")),
    )
    .with_attrs(attrs_from_text(attrs))
    .with_statements(vec![
        var_stmt(
            "oldValue",
            Some("String"),
            Some(ident(backing)),
            &[],
            Vec::new(),
        ),
        if_block(
            Expr::spanless(ExprKind::Binary {
                op: BinOp::BangEqEq,
                left: Box::new(ident("oldValue")),
                right: Box::new(ident("value")),
            }),
            vec![
                assign(ident(backing), ident("value")),
                expr_stmt(call(
                    ident("dispatchEvent"),
                    vec![create_update_event(
                        Expr::spanless(ExprKind::This),
                        "uid",
                        ident("oldValue"),
                        ident("value"),
                    )],
                )),
            ],
        ),
    ]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

/// Override-uid simple pair (already-IManaged branch of the
/// template): getter returns `this._backing`, setter assigns the
/// bare backing. `attrs` carries the original attribute string
/// (including `override`).
#[must_use]
pub fn managed_uid_override_getter(backing: &str, attrs: &str) -> String {
    let def = FunctionDef::new_getter(
        Symbol::intern("uid"),
        FunctionSig::new(Vec::new(), ty("String")),
    )
    .with_attrs(attrs_from_text(attrs))
    .with_metadata(bindable_meta(false))
    .with_statements(vec![ret(member(Expr::spanless(ExprKind::This), backing))]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

#[must_use]
pub fn managed_uid_override_setter(backing: &str, attrs: &str) -> String {
    let def = FunctionDef::new_setter(
        Symbol::intern("uid"),
        FunctionSig::new(vec![param("value", "String", None)], ty("void")),
    )
    .with_attrs(attrs_from_text(attrs))
    .with_statements(vec![assign(ident(backing), ident("value"))]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

/// The two `mx_internal` IManaged-section vars.
#[must_use]
pub fn managed_internal_vars() -> Vec<String> {
    vec![
        print_member(var_stmt(
            "referencedIds",
            Some("Object"),
            Some(Expr::spanless(ExprKind::Object(Vec::new()))),
            &["mx_internal"],
            Vec::new(),
        )),
        print_member(var_stmt(
            "destination",
            Some("String"),
            None,
            &["mx_internal"],
            Vec::new(),
        )),
    ]
}
