//! `StyleModule.vm` port: runtime style module.

use ash_ast::as3::ast::{
    BinOp, ClassDef, Expr, ExprKind, MetaData, Package, PackageItem, Param, Program, Stmt,
    StmtKind, TypeRef,
};
use ash_ids::Symbol;

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_embeds, collect_imports, font_face_embeds_with_path};
use super::emit::{
    EmitOutput, Gen, assign, bin_op, call_stmt, fn_stmt, ident, if_stmt, member, var_stmt,
};
use super::ir::StyleDefIr;
use super::module_bodies::{advanced_body, legacy_body};
use super::scaffold::{embed_vars, module_vars, unload_scaffolding};

/// Port of `StyleModule.vm`: `public class {module} extends ModuleBase
/// implements IStyleModule` with `setStyleDeclarations` (advanced
/// `setLocalStyle` path or legacy merged path), `Font.registerFont` tail and
/// the fixed `unload*` scaffolding.
#[must_use]
pub fn emit_style_module(
    sheet: &StyleSheet,
    opts: &CodegenOptions,
    resolved_dir: Option<&str>,
) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);
    let mut embeds = collect_embeds(&defs, resolved_dir);
    // Java: the `@font-face` `AtEmbed` mangled name hashes the embed
    // params incl. `_file` (the stylesheet path) — reconstruct it from
    // the resolved directory + `<module>.css`.
    let font_file_path = resolved_dir.map(|dir| format!("{dir}/{}.css", opts.module_name));
    let font_embeds = font_face_embeds_with_path(sheet, font_file_path.as_deref());
    embeds.extend(font_embeds.clone());

    let mut g = Gen::new();
    let mut items: Vec<PackageItem> = [
        "flash.system.Security",
        "flash.text.Font",
        "mx.core.mx_internal",
        "mx.modules.ModuleBase",
    ]
    .iter()
    .map(|path| {
        PackageItem::Import(ash_ast::as3::ast::Import::new(
            ash_ast::as3::ast::ImportPath::parse(path),
        ))
    })
    .collect();
    if opts.advanced {
        for path in ["mx.styles.CSSCondition", "mx.styles.CSSSelector"] {
            items.push(PackageItem::Import(ash_ast::as3::ast::Import::new(
                ash_ast::as3::ast::ImportPath::parse(path),
            )));
        }
    }
    for path in [
        "mx.styles.CSSStyleDeclaration",
        "mx.styles.StyleManager",
        "mx.styles.IStyleManager2",
        "mx.styles.IStyleModule",
    ] {
        items.push(PackageItem::Import(ash_ast::as3::ast::Import::new(
            ash_ast::as3::ast::ImportPath::parse(path),
        )));
    }
    for import in &imports {
        g.mark_import(&mut items, &import.path, import.line);
    }

    let module_name = &opts.module_name;
    let mut members = module_vars();
    members.extend(embed_vars(&embeds));
    members.push(fn_stmt(
        module_name,
        Vec::new(),
        None,
        &["public"],
        Vec::new(),
        vec![Stmt::new(StmtKind::SuperCall {
            args: Vec::new(),
            span: ash_ast::as3::Span::ZERO,
        })],
    ));
    members.push(set_style_declarations(&mut g, opts, &defs, &font_embeds));
    members.extend(unload_scaffolding());

    let class = ClassDef::new(Symbol::intern(module_name), members)
        .with_attrs(ash_ast::as3::ast::Attrs::from_strs(&["public"]))
        .with_base(Some(TypeRef::simple_spanless("ModuleBase")))
        .with_interfaces(vec![TypeRef::simple_spanless("IStyleModule")])
        .with_metadata(vec![MetaData::new("ExcludeClass", Vec::new())]);
    items.push(PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
        class,
    )))));
    let program = Program::new(vec![Package::new(None, items)], Vec::new());
    g.finish(&program)
}

fn set_style_declarations(
    g: &mut Gen,
    opts: &CodegenOptions,
    defs: &[StyleDefIr],
    font_embeds: &[super::ir::EmbedIr],
) -> Stmt {
    let mut body: Vec<Stmt> = vec![
        if_stmt(
            bin_op(BinOp::EqEq, ident("styleManager"), Expr::null()),
            assign(
                ident("styleManager"),
                Expr::call(
                    member(ident("StyleManager"), "getStyleManager"),
                    vec![Expr::null()],
                ),
            ),
        ),
        assign(
            Expr::member_name(Expr::spanless(ExprKind::This), "styleManager"),
            ident("styleManager"),
        ),
    ];
    if opts.advanced {
        body.push(var_stmt("conditions", Some("Array"), None, &[], Vec::new()));
        body.push(var_stmt(
            "condition",
            Some("CSSCondition"),
            None,
            &[],
            Vec::new(),
        ));
        body.push(var_stmt(
            "selector",
            Some("CSSSelector"),
            None,
            &[],
            Vec::new(),
        ));
    }
    for (name, ty) in [
        ("style", "CSSStyleDeclaration"),
        ("keys", "Array"),
        ("selectorString", "String"),
        ("effects", "Array"),
        ("addedEffects", "Array"),
    ] {
        body.push(var_stmt(name, Some(ty), None, &[], Vec::new()));
    }
    if opts.advanced {
        advanced_body(g, defs, &mut body);
    } else {
        legacy_body(g, defs, &mut body);
    }
    for embed in font_embeds {
        body.push(call_stmt(
            member(ident("Font"), "registerFont"),
            vec![ident(&embed.prop_name)],
        ));
    }
    fn_stmt(
        "setStyleDeclarations",
        vec![
            Param::new(Symbol::intern("styleManager"))
                .with_type(Some(TypeRef::simple_spanless("IStyleManager2"))),
        ],
        Some("void"),
        &["public"],
        Vec::new(),
        body,
    )
}
