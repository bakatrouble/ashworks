//! `StyleLibrary.vm` and `FontFaceRules.vm` ports.

use ash_ast::as3::ast::{
    Attrs, ClassDef, Import, ImportPath, MetaData, Package, PackageItem, Param, Program, Stmt,
    StmtKind, TypeRef,
};
use ash_ids::Symbol;

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_imports, font_face_embeds};
use super::emit::{EmitOutput, Gen, dotted, expr_stmt, fn_stmt};
use super::scaffold::embed_vars;

/// Port of `StyleLibrary.vm`: package imports plus an `[ExcludeClass]` shell.
/// (The template's class body really is just the import list repeated as
/// statements — reproduced faithfully.)
#[must_use]
pub fn emit_style_library(sheet: &StyleSheet, opts: &CodegenOptions) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);

    let mut g = Gen::new();
    let mut items: Vec<PackageItem> = Vec::new();
    for import in &imports {
        g.mark_import(&mut items, &import.path, import.line);
    }
    let members: Vec<Stmt> = imports
        .iter()
        .map(|import| expr_stmt(dotted(&import.path)))
        .collect();
    let class = ClassDef::new(Symbol::intern(&opts.module_name), members)
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_metadata(vec![MetaData::new("ExcludeClass", Vec::new())]);
    items.push(PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
        class,
    )))));
    let program = Program::new(vec![Package::new(None, items)], Vec::new());
    g.finish(&program)
}

/// Port of `FontFaceRules.vm`: `public class _FontFaceRules` with one
/// `[Embed(…)]` per `@font-face` rule and an empty `init`.
#[must_use]
pub fn emit_font_face_rules(sheet: &StyleSheet) -> EmitOutput {
    let embeds = font_face_embeds(sheet);

    let mut members = embed_vars(&embeds);
    members.push(fn_stmt(
        "init",
        vec![
            Param::new(Symbol::intern("fbs"))
                .with_type(Some(TypeRef::simple_spanless("IFlexModuleFactory"))),
        ],
        Some("void"),
        &["public", "static"],
        Vec::new(),
        Vec::new(),
    ));
    let class = ClassDef::new(Symbol::intern("_FontFaceRules"), members)
        .with_attrs(Attrs::from_strs(&["public"]));
    let items = vec![
        PackageItem::Import(Import::new(ImportPath::parse("mx.core.IFlexModuleFactory"))),
        PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(class)))),
    ];
    let program = Program::new(vec![Package::new(None, items)], Vec::new());
    Gen::new().finish(&program)
}
