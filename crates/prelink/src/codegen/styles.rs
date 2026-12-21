//! The `_<Main>_Styles` source (`StylesContainer.generateStyleSource` port),
//! built as ASTs.

use ash_ast::as3::ast::{
    BinOp, Expr, ExprKind, ForInit, MetaItem, Param, Stmt, StmtKind, TypeRef, UnOp, VarBinding,
    VarDef,
};
use ash_ids::Symbol;

use super::emit::{
    assign, bin_op, call_stmt, class_stmt, fn_stmt, ident, if_stmt, index_expr, member, metadata,
    package_program, quoted, render_program, var_stmt,
};

/// One `@Embed` asset carried by a `_Styles` unit.
#[derive(Debug, Clone, Default)]
pub struct EmbedAsset {
    /// Mangled property name (`_embed_css_…`).
    pub prop: String,
    /// Embed map attributes (`symbol`, `source`, …).
    pub attrs: Vec<(String, String)>,
    /// Whether this asset declares a font (`fontName` present).
    pub is_font: bool,
}

/// Inputs to [`emit_styles`].
#[derive(Debug, Clone, Default)]
pub struct StylesData {
    pub class_name: String,
    pub embeds: Vec<EmbedAsset>,
    /// Inheriting style names registered in `init` (empty in the driver
    /// today — discovery is a documented gap).
    pub inheriting_styles: Vec<String>,
}

/// The `_<Main>_Styles` source: embed carriers plus the static `init`
/// hook (mirrors `StylesContainer.generateStyleSource` structurally;
/// the filtered per-selector declaration body is a documented gap).
#[must_use]
pub fn emit_styles(data: &StylesData) -> String {
    let mut members: Vec<Stmt> = data
        .embeds
        .iter()
        .map(|embed| {
            var_stmt(
                &embed.prop,
                Some("Class"),
                None,
                &["private", "static"],
                vec![metadata(
                    "Embed",
                    embed
                        .attrs
                        .iter()
                        .map(|(key, value)| MetaItem::key_value(key.as_str(), value.clone()))
                        .collect(),
                )],
            )
        })
        .collect();
    members.push(init_function(data));
    let class = class_stmt(
        &data.class_name,
        None,
        &[],
        &["public"],
        vec![metadata("ExcludeClass", Vec::new())],
        members,
    );
    let imports: Vec<String> = [
        "mx.core.IFlexModuleFactory",
        "mx.core.mx_internal",
        "mx.styles.CSSCondition",
        "mx.styles.CSSSelector",
        "mx.styles.CSSStyleDeclaration",
        "mx.styles.IStyleManager2",
    ]
    .iter()
    .copied()
    .map(ToString::to_string)
    .collect();
    render_program(&package_program(None, &imports, vec![class]))
}

/// The static `init` hook (`generateStyleSource` body arm).
fn init_function(data: &StylesData) -> Stmt {
    let mut body: Vec<Stmt> = vec![
        var_stmt(
            "styleManager",
            Some("IStyleManager2"),
            Some(Expr::spanless(ExprKind::As {
                value: Box::new(Expr::call(
                    member(ident("fbs"), "getImplementation"),
                    vec![quoted("mx.styles::IStyleManager2")],
                )),
                ty: TypeRef::simple_spanless("IStyleManager2"),
            })),
            &[],
            Vec::new(),
        ),
        var_stmt("style", Some("CSSStyleDeclaration"), None, &[], Vec::new()),
    ];
    for embed in &data.embeds {
        if embed.is_font {
            body.push(call_stmt(
                member(ident("Font"), "registerFont"),
                vec![ident(&embed.prop)],
            ));
        }
    }
    if !data.inheriting_styles.is_empty() {
        body.push(var_stmt(
            "styleNames",
            Some("Array"),
            Some(Expr::spanless(ExprKind::Array(
                data.inheriting_styles.iter().map(|n| quoted(n)).collect(),
            ))),
            &[],
            Vec::new(),
        ));
        body.push(Stmt::new(StmtKind::For {
            init: Some(ForInit::Var(VarDef::new(
                false,
                vec![
                    VarBinding::new(Symbol::intern("i"))
                        .with_type(Some(TypeRef::simple_spanless("int")))
                        .with_init(Some(Expr::number("0"))),
                ],
            ))),
            cond: Some(bin_op(
                BinOp::Lt,
                ident("i"),
                member(ident("styleNames"), "length"),
            )),
            step: Some(Expr::spanless(ExprKind::Unary {
                op: UnOp::PostInc,
                operand: Box::new(ident("i")),
            })),
            body: Box::new(call_stmt(
                member(ident("styleManager"), "registerInheritingStyle"),
                vec![index_expr(ident("styleNames"), ident("i"))],
            )),
        }));
    }
    body.push(if_stmt(
        bin_op(BinOp::EqEq, ident("styleManager"), Expr::null()),
        assign(ident("style"), Expr::null()),
    ));
    fn_stmt(
        "init",
        vec![
            Param::new(Symbol::intern("fbs"))
                .with_type(Some(TypeRef::simple_spanless("IFlexModuleFactory"))),
        ],
        Some("void"),
        &["public", "static"],
        Vec::new(),
        body,
    )
}
