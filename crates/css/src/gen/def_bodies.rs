//! `StyleDef.vm` declaration bodies (advanced + legacy paths).

use ash_ast::as3::ast::{BinOp, Expr, ExprKind, FunctionDef, FunctionSig, Stmt, TypeRef, UnOp};

use super::emit::{
    assign, assign_effects_empty, bin_op, call_stmt, comment_stmt, ident, if_block, if_stmt,
    line_comment, member, new_call, value_expr, var_stmt,
};
use super::ir::{AdvancedDeclIr, StyleDefIr, source_ordered_props};
use super::scaffold::selector_ancestor;

fn not(expr: Expr) -> Expr {
    Expr::spanless(ExprKind::Unary {
        op: UnOp::Not,
        operand: Box::new(expr),
    })
}

fn factory_closure(assigns: Vec<Stmt>) -> Expr {
    let def = FunctionDef::new(
        None,
        FunctionSig::new(Vec::new(), Some(TypeRef::void_spanless())),
    )
    .with_statements(assigns);
    Expr::spanless(ExprKind::Function(Box::new(def)))
}

fn default_factory_assign(body: &mut Vec<Stmt>, factory_body: Vec<Stmt>) {
    body.push(if_block(
        bin_op(
            BinOp::EqEq,
            member(ident("style"), "defaultFactory"),
            Expr::null(),
        ),
        vec![assign(
            member(ident("style"), "defaultFactory"),
            factory_closure(factory_body),
        )],
    ));
}

/// One Flex 4 style declaration: selector setup, guarded `defaultFactory`
/// closure, then the effects array and the merged-style comparison.
pub(crate) fn advanced_decl(body: &mut Vec<Stmt>, decl: &AdvancedDeclIr, allow_dup: bool) {
    body.push(comment_stmt("//"));
    body.push(line_comment(&decl.selector_text));
    body.push(comment_stmt("//"));
    body.push(assign(ident("selector"), Expr::null()));
    body.push(assign(ident("conditions"), Expr::null()));
    selector_ancestor(&decl.chain, body);
    if allow_dup {
        body.push(assign(
            ident("style"),
            Expr::call(
                member(ident("styleManager"), "getStyleDeclaration"),
                vec![Expr::string(decl.selector_text.as_str())],
            ),
        ));
        body.push(if_block(
            not(ident("style")),
            vec![assign(
                ident("style"),
                new_call(
                    ident("CSSStyleDeclaration"),
                    vec![ident("selector"), ident("styleManager")],
                ),
            )],
        ));
    } else {
        body.push(assign(
            ident("mergedStyle"),
            Expr::call(
                member(ident("styleManager"), "getMergedStyleDeclaration"),
                vec![Expr::string(decl.selector_text.as_str())],
            ),
        ));
        body.push(assign(
            ident("style"),
            new_call(
                ident("CSSStyleDeclaration"),
                vec![
                    ident("selector"),
                    ident("styleManager"),
                    bin_op(BinOp::EqEq, ident("mergedStyle"), Expr::null()),
                ],
            ),
        ));
    }
    advanced_factory(body, decl);
    advanced_effects(body, decl);
    if !allow_dup {
        advanced_merged_compare(body);
    }
}

fn advanced_factory(body: &mut Vec<Stmt>, decl: &AdvancedDeclIr) {
    let mut factory_body: Vec<Stmt> = Vec::new();
    for block in &decl.blocks {
        let mut assigns: Vec<Stmt> = Vec::new();
        for prop in source_ordered_props(&block.props) {
            assigns.push(assign(
                Expr::member_name(Expr::spanless(ExprKind::This), &prop.name),
                value_expr(&prop.value),
            ));
        }
        if let Some(media) = &block.media {
            factory_body.push(if_block(
                Expr::call(
                    member(ident("styleManager"), "acceptMediaList"),
                    vec![Expr::string(media.as_str())],
                ),
                assigns,
            ));
        } else {
            factory_body.extend(assigns);
        }
    }
    default_factory_assign(body, factory_body);
}

fn advanced_effects(body: &mut Vec<Stmt>, decl: &AdvancedDeclIr) {
    if decl.has_effect_styles() {
        body.push(assign(
            ident("effects"),
            Expr::member_qualified(ident("style"), "mx_internal", "effects"),
        ));
        body.push(if_block(
            not(ident("effects")),
            vec![assign_effects_empty()],
        ));
    }
    for block in &decl.blocks {
        if block.effects.is_empty() {
            continue;
        }
        let mut stmts: Vec<Stmt> = Vec::new();
        for effect in &block.effects {
            stmts.push(call_stmt(
                member(ident("effects"), "push"),
                vec![Expr::string(effect.as_str())],
            ));
        }
        if let Some(media) = &block.media {
            body.push(if_block(
                Expr::call(
                    member(ident("styleManager"), "acceptMediaList"),
                    vec![Expr::string(media.as_str())],
                ),
                stmts,
            ));
        } else {
            body.extend(stmts);
        }
    }
}

fn advanced_merged_compare(body: &mut Vec<Stmt>) {
    let cond = bin_op(
        BinOp::And,
        bin_op(BinOp::BangEq, ident("mergedStyle"), Expr::null()),
        Expr::paren(bin_op(
            BinOp::Or,
            bin_op(
                BinOp::EqEq,
                member(ident("mergedStyle"), "defaultFactory"),
                Expr::null(),
            ),
            Expr::call(
                member(ident("ObjectUtil"), "compare"),
                vec![
                    new_call(member(ident("style"), "defaultFactory"), Vec::new()),
                    new_call(member(ident("mergedStyle"), "defaultFactory"), Vec::new()),
                ],
            ),
        )),
    );
    body.push(if_block(
        cond,
        vec![call_stmt(
            member(ident("styleManager"), "setStyleDeclaration"),
            vec![
                Expr::member_qualified(ident("style"), "mx_internal", "selectorString"),
                ident("style"),
                Expr::boolean(false),
            ],
        )],
    ));
}

pub(crate) fn emit_legacy_style_defs(defs: &[StyleDefIr], allow_dup: bool, body: &mut Vec<Stmt>) {
    let mut first = true;
    for def in defs {
        if first {
            body.push(var_stmt(
                "style",
                Some("CSSStyleDeclaration"),
                None,
                &[],
                Vec::new(),
            ));
            body.push(var_stmt("effects", Some("Array"), None, &[], Vec::new()));
            if !allow_dup {
                body.push(var_stmt(
                    "mergedStyle",
                    Some("CSSStyleDeclaration"),
                    None,
                    &[],
                    Vec::new(),
                ));
            }
            first = false;
        }
        legacy_def(body, def, allow_dup);
    }
}

fn legacy_def(body: &mut Vec<Stmt>, def: &StyleDefIr, allow_dup: bool) {
    let type_name = def.type_name();
    // `getStyleDeclaration` keys on `is_type_selector` alone; the
    // `setStyleDeclaration` calls also treat `global`/`*` subjects
    // as plain (template conditions preserved verbatim).
    let plain = def.is_type_selector || def.subject == "global" || def.subject == "*";
    let selector = if plain {
        type_name.clone()
    } else {
        format!(".{type_name}")
    };
    let dotted = format!(".{type_name}");
    if allow_dup {
        let get_selector = if def.is_type_selector {
            &type_name
        } else {
            &dotted
        };
        body.push(assign(
            ident("style"),
            Expr::call(
                member(ident("styleManager"), "getStyleDeclaration"),
                vec![Expr::string(get_selector.as_str())],
            ),
        ));
        body.push(if_block(
            not(ident("style")),
            vec![
                assign(
                    ident("style"),
                    new_call(
                        ident("CSSStyleDeclaration"),
                        vec![Expr::null(), ident("styleManager")],
                    ),
                ),
                call_stmt(
                    member(ident("styleManager"), "setStyleDeclaration"),
                    vec![
                        Expr::string(selector.as_str()),
                        ident("style"),
                        Expr::boolean(false),
                    ],
                ),
            ],
        ));
    } else {
        let get_selector = if def.is_type_selector {
            &type_name
        } else {
            &dotted
        };
        body.push(assign(
            ident("mergedStyle"),
            Expr::call(
                member(ident("styleManager"), "getStyleDeclaration"),
                vec![Expr::string(get_selector.as_str())],
            ),
        ));
        body.push(assign(
            ident("style"),
            new_call(
                ident("CSSStyleDeclaration"),
                vec![Expr::null(), ident("styleManager")],
            ),
        ));
    }
    let mut factory_assigns: Vec<Stmt> = Vec::new();
    for prop in source_ordered_props(&def.styles) {
        factory_assigns.push(assign(
            Expr::member_name(Expr::spanless(ExprKind::This), &prop.name),
            value_expr(&prop.value),
        ));
    }
    default_factory_assign(body, factory_assigns);
    if !def.effect_styles.is_empty() {
        legacy_effects(body, def);
    }
    let set_decl = call_stmt(
        member(ident("styleManager"), "setStyleDeclaration"),
        vec![
            Expr::string(selector.as_str()),
            ident("style"),
            Expr::boolean(false),
        ],
    );
    if allow_dup {
        body.push(set_decl);
    } else {
        body.push(if_stmt(
            bin_op(
                BinOp::Or,
                bin_op(BinOp::EqEq, ident("mergedStyle"), Expr::null()),
                not(Expr::call(
                    Expr::member_qualified(ident("mergedStyle"), "mx_internal", "equals"),
                    vec![ident("style")],
                )),
            ),
            set_decl,
        ));
    }
}

fn legacy_effects(body: &mut Vec<Stmt>, def: &StyleDefIr) {
    body.push(assign(
        ident("effects"),
        Expr::member_qualified(ident("style"), "mx_internal", "effects"),
    ));
    body.push(if_block(
        not(ident("effects")),
        vec![assign_effects_empty()],
    ));
    for effect in &def.effect_styles {
        body.push(call_stmt(
            member(ident("effects"), "push"),
            vec![Expr::string(effect.as_str())],
        ));
    }
}
