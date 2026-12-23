//! Bindable accessor wrapper declarations (`BindableProperty.vm`).

use super::{
    access_attrs, assign, attrs_refs, bin_op, bindable_meta, call, expr_stmt, ident, if_block,
    member, print_member, ret, ty, var_stmt,
};
use ash_ast::as3::ast::{Attrs, BinOp, Expr, ExprKind, FunctionDef, FunctionSig, Stmt, StmtKind};
use ash_ids::Symbol;

use super::dispatcher::param;

fn owner_expr(is_static: bool, class_name: &str) -> Expr {
    if is_static {
        ident(class_name)
    } else {
        Expr::spanless(ExprKind::This)
    }
}

/// `function get <name>():<ty>` carrying the synthesized
/// `[Bindable(event="propertyChange")]` (`BindableProperty.vm` step 3).
/// Static getters read through the class name, instance through `this`.
#[must_use]
pub fn bindable_getter(
    name: &str,
    ty_text: &str,
    backing: &str,
    is_static: bool,
    vis: crate::ast::Visibility,
    class_name: &str,
) -> String {
    let def = FunctionDef::new_getter(
        Symbol::intern(name),
        FunctionSig::new(Vec::new(), ty(ty_text)),
    )
    .with_attrs(Attrs::from_words(attrs_refs(&access_attrs(vis, is_static))))
    .with_metadata(bindable_meta(false))
    .with_statements(vec![ret(member(
        owner_expr(is_static, class_name),
        backing,
    ))]);
    print_member(Stmt::new(StmtKind::Function(def)))
}

pub(super) fn create_update_event(source: Expr, name: &str, old: Expr, value: Expr) -> Expr {
    call(
        member(
            Expr::dotted("mx.events.PropertyChangeEvent"),
            "createUpdateEvent",
        ),
        vec![source, Expr::string(name.to_string()), old, value],
    )
}

/// Wrapped setter (`BindableProperty.vm` step 4): `oldValue` reads via
/// the property for getter/setter pairs (`this.<name>` invoking the
/// user getter), via the backing slot otherwise; assignment always
/// targets the backing — for pairs that is the renamed user setter.
/// Getter/setter wrappers carry the synthesized Bindable metadata;
/// static dispatch goes through a null-checked `eventDispatcher` local.
#[must_use]
pub fn bindable_setter(
    name: &str,
    ty_text: &str,
    backing: &str,
    is_static: bool,
    vis: crate::ast::Visibility,
    class_name: &str,
    is_function: bool,
) -> String {
    let owner = owner_expr(is_static, class_name);
    let access = if is_function { name } else { backing };
    let mut dispatch: Vec<Stmt> = Vec::new();
    if is_static {
        dispatch.push(var_stmt(
            "eventDispatcher",
            Some("flash.events.IEventDispatcher"),
            Some(member(ident(class_name), "staticEventDispatcher")),
            &[],
            Vec::new(),
        ));
        dispatch.push(if_block(
            bin_op(
                BinOp::And,
                bin_op(BinOp::BangEq, ident("eventDispatcher"), Expr::null()),
                call(
                    member(ident("eventDispatcher"), "hasEventListener"),
                    vec![Expr::string("propertyChange".to_string())],
                ),
            ),
            vec![expr_stmt(call(
                member(ident("eventDispatcher"), "dispatchEvent"),
                vec![create_update_event(
                    ident(class_name),
                    name,
                    ident("oldValue"),
                    ident("value"),
                )],
            ))],
        ));
    } else {
        dispatch.push(if_block(
            call(
                member(Expr::spanless(ExprKind::This), "hasEventListener"),
                vec![Expr::string("propertyChange".to_string())],
            ),
            vec![expr_stmt(call(
                member(Expr::spanless(ExprKind::This), "dispatchEvent"),
                vec![create_update_event(
                    Expr::spanless(ExprKind::This),
                    name,
                    ident("oldValue"),
                    ident("value"),
                )],
            ))],
        ));
    }
    let mut inner: Vec<Stmt> = vec![assign(member(owner.clone(), backing), ident("value"))];
    inner.extend(dispatch);
    let def = FunctionDef::new_setter(
        Symbol::intern(name),
        FunctionSig::new(vec![param("value", ty_text, None)], ty("void")),
    )
    .with_attrs(Attrs::from_words(attrs_refs(&access_attrs(vis, is_static))))
    .with_metadata(if is_function {
        bindable_meta(false)
    } else {
        Vec::new()
    })
    .with_statements(vec![
        var_stmt(
            "oldValue",
            Some("Object"),
            Some(member(owner, access)),
            &[],
            Vec::new(),
        ),
        Stmt::new(StmtKind::If {
            cond: Expr::spanless(ExprKind::Binary {
                op: BinOp::BangEqEq,
                left: Box::new(ident("oldValue")),
                right: Box::new(ident("value")),
            }),
            then_branch: Box::new(Stmt::new(StmtKind::Block(inner))),
            else_branch: None,
        }),
    ]);
    print_member(Stmt::new(StmtKind::Function(def)))
}
