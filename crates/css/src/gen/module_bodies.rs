//! `StyleModule.vm` declaration bodies (advanced + legacy paths).

use ash_ast::as3::ast::{BinOp, Expr, ExprKind, Stmt, UnOp};

use super::emit::{
    Gen, assign, assign_effects_empty, bin_op, call_stmt, ident, if_block, index_expr,
    line_comment, member, new_call, value_expr,
};
use super::ir::{AdvancedDeclIr, DeclBlockIr, StyleDefIr, source_ordered_props};
use super::scaffold::selector_ancestor;

fn not(expr: Expr) -> Expr {
    Expr::spanless(ExprKind::Unary {
        op: UnOp::Not,
        operand: Box::new(expr),
    })
}

fn append_global_style_setup(body: &mut Vec<Stmt>) {
    body.push(assign(
        member(ident("styleManager"), "stylesRoot"),
        Expr::null(),
    ));
    body.push(call_stmt(
        member(ident("styleManager"), "initProtoChainRoots"),
        Vec::new(),
    ));
    body.push(assign(ident("unloadGlobal"), Expr::boolean(true)));
}

pub(crate) fn emit_advanced_style_defs(g: &mut Gen, defs: &[StyleDefIr], body: &mut Vec<Stmt>) {
    for def in defs {
        for decl in &def.declarations {
            advanced_decl(g, decl, body);
        }
        if def.subject == "global" {
            append_global_style_setup(body);
        }
    }
}

fn advanced_decl(g: &mut Gen, decl: &AdvancedDeclIr, body: &mut Vec<Stmt>) {
    body.push(assign(ident("selector"), Expr::null()));
    body.push(assign(ident("conditions"), Expr::null()));
    selector_ancestor(&decl.chain, body);
    body.push(line_comment(&decl.selector_text));
    body.push(assign(
        ident("selectorString"),
        Expr::string(decl.selector_text.as_str()),
    ));
    body.push(assign(
        ident("style"),
        Expr::call(
            member(ident("styleManager"), "getStyleDeclaration"),
            vec![ident("selectorString")],
        ),
    ));
    body.push(if_block(
        not(ident("style")),
        vec![
            assign(
                ident("style"),
                new_call(
                    ident("CSSStyleDeclaration"),
                    vec![ident("selector"), ident("styleManager")],
                ),
            ),
            call_stmt(
                member(ident("selectors"), "push"),
                vec![ident("selectorString")],
            ),
        ],
    ));
    body.push(assign(
        ident("keys"),
        index_expr(ident("overrideMap"), ident("selectorString")),
    ));
    body.push(if_block(
        bin_op(BinOp::EqEq, ident("keys"), Expr::null()),
        vec![
            assign(ident("keys"), Expr::spanless(ExprKind::Array(Vec::new()))),
            assign(
                index_expr(ident("overrideMap"), ident("selectorString")),
                ident("keys"),
            ),
        ],
    ));
    for block in &decl.blocks {
        let props = block_props(g, block);
        if let Some(media) = &block.media {
            body.push(if_block(
                Expr::call(
                    member(ident("styleManager"), "acceptMediaList"),
                    vec![Expr::string(media.as_str())],
                ),
                props,
            ));
        } else {
            body.extend(props);
        }
    }
    if decl.has_effect_styles() {
        advanced_effects(decl, body);
    }
}

fn advanced_effects(decl: &AdvancedDeclIr, body: &mut Vec<Stmt>) {
    body.push(assign(
        ident("addedEffects"),
        new_call(ident("Array"), Vec::new()),
    ));
    body.push(assign(
        ident("effects"),
        Expr::member_qualified(ident("style"), "mx_internal", "effects"),
    ));
    body.push(if_block(
        not(ident("effects")),
        vec![assign_effects_empty()],
    ));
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
            stmts.push(call_stmt(
                member(ident("addedEffects"), "push"),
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
    body.push(assign(
        index_expr(
            Expr::member_name(Expr::spanless(ExprKind::This), "effectMap"),
            ident("selectorString"),
        ),
        ident("addedEffects"),
    ));
}

/// `style.mx_internal::setLocalStyle(name, value); keys.push(name);` per prop.
fn block_props(g: &mut Gen, block: &DeclBlockIr) -> Vec<Stmt> {
    let mut stmts: Vec<Stmt> = Vec::new();
    for prop in source_ordered_props(&block.props) {
        g.mark(
            &mut stmts,
            call_stmt(
                Expr::member_qualified(ident("style"), "mx_internal", "setLocalStyle"),
                vec![Expr::string(prop.name.as_str()), value_expr(&prop.value)],
            ),
            prop.line,
        );
        stmts.push(call_stmt(
            member(ident("keys"), "push"),
            vec![Expr::string(prop.name.as_str())],
        ));
    }
    stmts
}

pub(crate) fn emit_legacy_style_defs(g: &mut Gen, defs: &[StyleDefIr], body: &mut Vec<Stmt>) {
    for def in defs {
        legacy_def(g, def, body);
        if def.subject == "global" {
            append_global_style_setup(body);
        }
    }
}

fn legacy_def(g: &mut Gen, def: &StyleDefIr, body: &mut Vec<Stmt>) {
    let type_name = def.type_name();
    let selector_text = if def.is_type_selector || def.subject == "global" || def.subject == "*" {
        type_name.clone()
    } else {
        format!(".{type_name}")
    };
    body.push(assign(
        ident("selectorString"),
        Expr::string(selector_text.as_str()),
    ));
    body.push(assign(
        ident("style"),
        Expr::call(
            member(ident("styleManager"), "getStyleDeclaration"),
            vec![ident("selectorString")],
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
                    ident("selectorString"),
                    ident("style"),
                    Expr::boolean(false),
                ],
            ),
            call_stmt(
                member(ident("selectors"), "push"),
                vec![ident("selectorString")],
            ),
        ],
    ));
    body.push(assign(
        ident("keys"),
        index_expr(ident("overrideMap"), ident("selectorString")),
    ));
    body.push(if_block(
        bin_op(BinOp::EqEq, ident("keys"), Expr::null()),
        vec![
            assign(ident("keys"), Expr::spanless(ExprKind::Array(Vec::new()))),
            assign(
                index_expr(ident("overrideMap"), ident("selectorString")),
                ident("keys"),
            ),
        ],
    ));
    for prop in source_ordered_props(&def.styles) {
        g.mark(
            body,
            call_stmt(
                Expr::member_qualified(ident("style"), "mx_internal", "setLocalStyle"),
                vec![Expr::string(prop.name.as_str()), value_expr(&prop.value)],
            ),
            prop.line,
        );
        body.push(call_stmt(
            member(ident("keys"), "push"),
            vec![Expr::string(prop.name.as_str())],
        ));
    }
    if !def.effect_styles.is_empty() {
        legacy_effects(def, body);
    }
}

fn legacy_effects(def: &StyleDefIr, body: &mut Vec<Stmt>) {
    body.push(assign(
        ident("effects"),
        Expr::member_qualified(ident("style"), "mx_internal", "effects"),
    ));
    body.push(if_block(
        not(ident("effects")),
        vec![assign_effects_empty()],
    ));
    body.push(assign(
        ident("addedEffects"),
        new_call(ident("Array"), Vec::new()),
    ));
    for effect in &def.effect_styles {
        body.push(call_stmt(
            member(ident("effects"), "push"),
            vec![Expr::string(effect.as_str())],
        ));
        body.push(call_stmt(
            member(ident("addedEffects"), "push"),
            vec![Expr::string(effect.as_str())],
        ));
    }
    body.push(assign(
        index_expr(
            Expr::member_name(Expr::spanless(ExprKind::This), "effectMap"),
            ident("selectorString"),
        ),
        ident("addedEffects"),
    ));
}
