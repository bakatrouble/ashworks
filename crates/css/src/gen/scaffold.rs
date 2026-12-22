//! Fixed `StyleModule.vm` scaffolding: the private-var block with
//! `allowDomains()` and the `unload*` methods, as AST statements.

use ash_ast::as3::ast::{
    BinOp, Expr, ExprKind, ForInBinding, ForInit, MetaData, MetaItem, Stmt, StmtKind, UnOp,
};

use super::ir::{EmbedIr, SelectorNodeIr};

use super::emit::{
    assign, block, call_stmt, doc_private, fn_stmt, ident, if_block, if_stmt, line_comment, member,
    ret, var_def, var_stmt,
};
use ash_ast::as3::ast::AssignOp;
use ash_ast::as3::ast::Selector;
use ash_ast::as3::ast::SelectorKind;

fn bin(op: BinOp, left: Expr, right: Expr) -> Expr {
    Expr::spanless(ExprKind::Binary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

fn ne_null(expr: Expr) -> Expr {
    bin(BinOp::BangEq, expr, Expr::null())
}

fn index(base: Expr, idx: Expr) -> Expr {
    Expr::spanless(ExprKind::Member {
        base: Box::new(base),
        selector: Selector::spanless(SelectorKind::Computed(Box::new(idx))),
    })
}

/// `for (init; cond; step) { body }`.
fn for_stmt(init: ForInit, cond: Expr, step: Expr, body: Vec<Stmt>) -> Stmt {
    Stmt::new(StmtKind::For {
        init: Some(init),
        cond: Some(cond),
        step: Some(step),
        body: Box::new(block(body)),
    })
}

fn post_inc(name: &str) -> Expr {
    Expr::spanless(ExprKind::Unary {
        op: UnOp::PostInc,
        operand: Box::new(ident(name)),
    })
}

/// The fixed private-var + `allowDomains` block of the module shell.
pub(crate) fn module_vars() -> Vec<Stmt> {
    let mut out = Vec::new();
    for (name, ty, init) in [
        (
            "selectors",
            "Array",
            Some(Expr::spanless(ExprKind::Array(Vec::new()))),
        ),
        (
            "overrideMap",
            "Object",
            Some(Expr::spanless(ExprKind::Object(Vec::new()))),
        ),
        (
            "effectMap",
            "Object",
            Some(Expr::spanless(ExprKind::Object(Vec::new()))),
        ),
        ("unloadGlobal", "Boolean", None),
        ("styleManager", "IStyleManager2", None),
    ] {
        out.push(doc_private());
        out.push(var_stmt(name, Some(ty), init, &["private"], Vec::new()));
    }
    out.push(doc_private());
    out.push(var_stmt(
        "domainsAllowed",
        Some("Boolean"),
        Some(Expr::call(ident("allowDomains"), Vec::new())),
        &["private", "static"],
        Vec::new(),
    ));
    out.push(doc_private());
    out.push(fn_stmt(
        "allowDomains",
        Vec::new(),
        Some("Boolean"),
        &["private", "static"],
        Vec::new(),
        vec![
            line_comment("allowDomain not allowed in AIR"),
            if_stmt(
                bin(
                    BinOp::BangEq,
                    member(ident("Security"), "sandboxType"),
                    Expr::string("application"),
                ),
                call_stmt(
                    member(ident("Security"), "allowDomain"),
                    vec![Expr::string("*")],
                ),
            ),
            ret(Expr::boolean(true)),
        ],
    ));
    out
}

/// The fixed `unload` / `unloadOverrides` / `unloadStyleDeclarations`.
pub(crate) fn unload_scaffolding() -> Vec<Stmt> {
    vec![
        fn_stmt(
            "unload",
            Vec::new(),
            Some("void"),
            &["public"],
            Vec::new(),
            vec![
                call_stmt(ident("unloadOverrides"), Vec::new()),
                call_stmt(ident("unloadStyleDeclarations"), Vec::new()),
                if_block(
                    ident("unloadGlobal"),
                    vec![
                        assign(member(ident("styleManager"), "stylesRoot"), Expr::null()),
                        call_stmt(
                            member(ident("styleManager"), "initProtoChainRoots"),
                            Vec::new(),
                        ),
                    ],
                ),
            ],
        ),
        unload_overrides(),
        unload_style_declarations(),
    ]
}

fn clear_override_loop() -> Stmt {
    for_stmt(
        ForInit::Expr(Expr::spanless(ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(ident("i")),
            value: Box::new(Expr::number("0")),
        })),
        bin(BinOp::Lt, ident("i"), ident("numKeys")),
        post_inc("i"),
        vec![call_stmt(
            Expr::member_qualified(ident("style"), "mx_internal", "clearOverride"),
            vec![index(ident("keys"), ident("i"))],
        )],
    )
}

fn effects_splice_loop() -> Stmt {
    for_stmt(
        ForInit::Expr(Expr::spanless(ExprKind::Assign {
            op: AssignOp::Eq,
            target: Box::new(ident("i")),
            value: Box::new(Expr::number("0")),
        })),
        bin(BinOp::Lt, ident("i"), ident("numKeys")),
        post_inc("i"),
        vec![
            assign(
                ident("index"),
                Expr::call(
                    member(ident("effects"), "indexOf"),
                    vec![index(ident("numKeys"), ident("i"))],
                ),
            ),
            if_block(
                bin(BinOp::GtEq, ident("index"), Expr::number("0")),
                vec![call_stmt(
                    member(ident("effects"), "splice"),
                    vec![ident("index"), Expr::number("1")],
                )],
            ),
        ],
    )
}

fn unload_overrides() -> Stmt {
    let body = vec![
        Stmt::new(StmtKind::ForIn {
            each: false,
            binding: ForInBinding::Var(var_def("selector", Some("String"), None)),
            target: ident("overrideMap"),
            body: Box::new(block(vec![
                var_stmt(
                    "style",
                    Some("CSSStyleDeclaration"),
                    Some(Expr::call(
                        member(ident("styleManager"), "getStyleDeclaration"),
                        vec![ident("selector")],
                    )),
                    &[],
                    Vec::new(),
                ),
                if_block(
                    ne_null(ident("style")),
                    vec![
                        var_stmt(
                            "keys",
                            Some("Array"),
                            Some(index(ident("overrideMap"), ident("selector"))),
                            &[],
                            Vec::new(),
                        ),
                        var_stmt("numKeys", Some("int"), None, &[], Vec::new()),
                        var_stmt("i", Some("uint"), None, &[], Vec::new()),
                        if_block(
                            ne_null(ident("keys")),
                            vec![
                                assign(ident("numKeys"), member(ident("keys"), "length")),
                                clear_override_loop(),
                            ],
                        ),
                        assign(ident("keys"), index(ident("effectMap"), ident("selector"))),
                        if_block(
                            ne_null(ident("keys")),
                            vec![
                                assign(ident("numKeys"), member(ident("keys"), "length")),
                                var_stmt("index", Some("uint"), None, &[], Vec::new()),
                                var_stmt(
                                    "effects",
                                    Some("Array"),
                                    Some(Expr::member_qualified(
                                        ident("style"),
                                        "mx_internal",
                                        "effects",
                                    )),
                                    &[],
                                    Vec::new(),
                                ),
                                effects_splice_loop(),
                            ],
                        ),
                    ],
                ),
            ])),
        }),
        assign(ident("overrideMap"), Expr::null()),
        assign(ident("effectMap"), Expr::null()),
    ];
    fn_stmt(
        "unloadOverrides",
        Vec::new(),
        Some("void"),
        &["private"],
        Vec::new(),
        body,
    )
}

fn unload_style_declarations() -> Stmt {
    let body = vec![
        var_stmt(
            "numSelectors",
            Some("int"),
            Some(member(ident("selectors"), "length")),
            &[],
            Vec::new(),
        ),
        for_stmt(
            ForInit::Var(var_def("i", Some("int"), Some(Expr::number("0")))),
            bin(BinOp::Lt, ident("i"), ident("numSelectors")),
            post_inc("i"),
            vec![
                var_stmt(
                    "selector",
                    Some("String"),
                    Some(index(ident("selectors"), ident("i"))),
                    &[],
                    Vec::new(),
                ),
                call_stmt(
                    member(ident("styleManager"), "clearStyleDeclaration"),
                    vec![ident("selector"), Expr::boolean(false)],
                ),
            ],
        ),
        assign(ident("selectors"), Expr::null()),
    ];
    fn_stmt(
        "unloadStyleDeclarations",
        Vec::new(),
        Some("void"),
        &["private"],
        Vec::new(),
        body,
    )
}

/// `[Embed(k=v, …)]` + backing var (the `$atEmbed` loop shared by
/// `StyleDef.vm`, `StyleModule.vm` and `FontFaceRules.vm`).
pub(crate) fn embed_vars(embeds: &[EmbedIr]) -> Vec<Stmt> {
    embeds
        .iter()
        .map(|embed| {
            let items: Vec<MetaItem> = embed
                .attrs
                .iter()
                .map(|(key, value)| MetaItem::key_value(key.as_str(), value.clone()))
                .collect();
            var_stmt(
                &embed.prop_name,
                Some(embed.ty()),
                None,
                &["private", "static"],
                vec![MetaData::new("Embed", items)],
            )
        })
        .collect()
}

/// The recursive `selectorAncestor` / `styleSelectorAncestor` macro:
/// outermost ancestor first, each node linked to the previous `selector`.
pub(crate) fn selector_ancestor(chain: &[SelectorNodeIr], out: &mut Vec<Stmt>) {
    for node in chain {
        if node.conditions.is_empty() {
            out.push(assign(ident("conditions"), Expr::null()));
        } else {
            out.push(assign(
                ident("conditions"),
                Expr::spanless(ExprKind::Array(Vec::new())),
            ));
            for (kind, value) in &node.conditions {
                out.push(assign(
                    ident("condition"),
                    Expr::spanless(ExprKind::New {
                        callee: Box::new(ident("CSSCondition")),
                        args: vec![Expr::string(kind.as_str()), Expr::string(value.as_str())],
                    }),
                ));
                out.push(call_stmt(
                    member(ident("conditions"), "push"),
                    vec![ident("condition")],
                ));
            }
        }
        out.push(assign(
            ident("selector"),
            Expr::spanless(ExprKind::New {
                callee: Box::new(ident("CSSSelector")),
                args: vec![
                    Expr::string(node.value.as_str()),
                    ident("conditions"),
                    ident("selector"),
                ],
            }),
        ));
    }
}
