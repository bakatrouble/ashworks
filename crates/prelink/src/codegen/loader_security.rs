//! The `allowDomain` / `preloadedRSLs` security wrappers
//! (`codegenModuleFactorySecurityWrapper` port), built as ASTs.

use ash_ast::as3::ast::{BinOp, Expr, ExprKind, ForInBinding, Param, Stmt, TypeRef};
use ash_ids::Symbol;

use super::super::emit::{
    assign, bin_op, call_stmt, comment_stmt, doc_comment, fn_stmt, for_in_stmt, getter_stmt, ident,
    if_block, if_stmt, index_expr, line_comment, member, new_call, not_expr, quoted, ret, var_def,
    var_stmt,
};
use ash_ast::as3::ast::Selector;
use ash_ast::as3::ast::SelectorKind;

/// The `allowDomain` / `preloadedRSLs` security wrappers (mirrors
/// `codegenModuleFactorySecurityWrapper`, application flavor).
pub(super) fn security_wrappers() -> Vec<Stmt> {
    let mut members = vec![
        doc_comment(&["@private"]),
        comment_stmt("// key: LoaderInfo, value: Vector.<RSLData>"),
        var_stmt(
            "_preloadedRSLs",
            Some("Dictionary"),
            None,
            &["private"],
            Vec::new(),
        ),
        doc_comment(&["@private"]),
        var_stmt(
            "_allowDomainParameters",
            Some("Vector.<Array>"),
            None,
            &["private"],
            Vec::new(),
        ),
        doc_comment(&["@private"]),
        var_stmt(
            "_allowInsecureDomainParameters",
            Some("Vector.<Array>"),
            None,
            &["private"],
            Vec::new(),
        ),
        doc_comment(&[
            "@private",
            "The RSLs loaded by this system manager before the application",
            "starts. RSLs loaded by the application are not included in this list.",
        ]),
        getter_stmt(
            "preloadedRSLs",
            Some("Dictionary"),
            &["override", "public"],
            vec![
                if_stmt(
                    bin_op(BinOp::EqEq, ident("_preloadedRSLs"), Expr::null()),
                    assign(
                        ident("_preloadedRSLs"),
                        new_call(ident("Dictionary"), vec![Expr::boolean(true)]),
                    ),
                ),
                ret(Some(ident("_preloadedRSLs"))),
            ],
        ),
    ];
    for method in ["allowDomain", "allowInsecureDomain"] {
        members.extend(allow_domain_member(method));
    }
    members.push(doc_comment(&["@private"]));
    members.push(fn_stmt(
        "addPreloadedRSLHandler",
        vec![
            Param::new(Symbol::intern("event"))
                .with_type(Some(TypeRef::simple_spanless("RSLEvent"))),
        ],
        Some("void"),
        &["private"],
        Vec::new(),
        add_preloaded_rsl_handler_stmts(),
    ));
    members
}

/// One `allowDomain`/`allowInsecureDomain` wrapper
/// (`codegenModuleFactorySecurityWrapper` per-method arm).
fn allow_domain_member(method: &str) -> Vec<Stmt> {
    let prop = format!("{method}InRSL");
    let cap = if method == "allowDomain" {
        "_allowDomainParameters"
    } else {
        "_allowInsecureDomainParameters"
    };
    let body = vec![
        call_stmt(
            member(member(ident("Security"), method), "apply"),
            vec![Expr::null(), ident("domains")],
        ),
        for_in_stmt(
            ForInBinding::Var(var_def("loaderInfo", Some("Object"), None)),
            ident("_preloadedRSLs"),
            false,
            vec![if_stmt(
                bin_op(
                    BinOp::And,
                    member(ident("loaderInfo"), "content"),
                    bin_op(
                        BinOp::In,
                        quoted(&prop),
                        member(ident("loaderInfo"), "content"),
                    ),
                ),
                call_stmt(
                    member(
                        index_expr(member(ident("loaderInfo"), "content"), quoted(&prop)),
                        "apply",
                    ),
                    vec![Expr::null(), ident("domains")],
                ),
            )],
        ),
        if_stmt(
            not_expr(ident(cap)),
            assign(ident(cap), new_call(dotted_vector_array(), Vec::new())),
        ),
        call_stmt(member(ident(cap), "push"), vec![ident("domains")]),
        line_comment(
            "Run our handler before the default handlers so the RSL is trusted before the",
        ),
        line_comment("default handlers run."),
        call_stmt(
            ident("addEventListener"),
            vec![
                Expr::dotted("RSLEvent.RSL_ADD_PRELOADED"),
                ident("addPreloadedRSLHandler"),
                Expr::boolean(false),
                Expr::number("50"),
            ],
        ),
    ];
    let mut out = vec![comment_stmt(&format!(
        "/**\n     *  @private\n     *  Calls Security.{method}() for the SWF associated with this IFlexModuleFactory\n     *  plus all the SWFs assocatiated with RSLs preLoaded by this IFlexModuleFactory.\n     *\n     */"
    ))];
    // Rest parameter: the template spells `... domains`; the AST
    // Param rest form prints `...domains`, so the name carries the
    // template spelling with rest=false.
    let param = Param::new(Symbol::intern("... domains"));
    out.push(fn_stmt(
        method,
        vec![param],
        Some("void"),
        &["override", "public"],
        Vec::new(),
        body,
    ));
    out
}

fn dotted_vector_array() -> Expr {
    // `new Vector.<Array>()`: ApplyType selector on the Vector ident.
    Expr::spanless(ExprKind::Member {
        base: Box::new(ident("Vector")),
        selector: Selector::spanless(SelectorKind::ApplyType(vec![TypeRef::simple_spanless(
            "Array",
        )])),
    })
}

/// `addPreloadedRSLHandler` body (replays the recorded domain
/// parameters against each preloaded RSL's content).
fn add_preloaded_rsl_handler_stmts() -> Vec<Stmt> {
    let domain_if = |flag: &str, params: &str, prop: &str| {
        if_block(
            bin_op(BinOp::And, ident(flag), ident(params)),
            vec![for_in_stmt(
                ForInBinding::Expr(ident("domains")),
                ident(params),
                true,
                vec![if_stmt(
                    bin_op(
                        BinOp::In,
                        quoted(prop),
                        member(ident("loaderInfo"), "content"),
                    ),
                    call_stmt(
                        member(
                            index_expr(member(ident("loaderInfo"), "content"), quoted(prop)),
                            "apply",
                        ),
                        vec![Expr::null(), ident("domains")],
                    ),
                )],
            )],
        )
    };
    vec![
        var_stmt(
            "loaderInfo",
            Some("LoaderInfo"),
            Some(member(ident("event"), "loaderInfo")),
            &[],
            Vec::new(),
        ),
        if_stmt(
            bin_op(
                BinOp::Or,
                not_expr(ident("loaderInfo")),
                not_expr(member(ident("loaderInfo"), "content")),
            ),
            ret(None),
        ),
        var_stmt("domains", Some("Array"), None, &[], Vec::new()),
        domain_if(
            "allowDomainsInNewRSLs",
            "_allowDomainParameters",
            "allowDomainInRSL",
        ),
        domain_if(
            "allowInsecureDomainsInNewRSLs",
            "_allowInsecureDomainParameters",
            "allowInsecureDomainInRSL",
        ),
    ]
}
