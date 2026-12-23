//! `StyleDef.vm` port: per-subject mix-in class.

use ash_ast::as3::ast::{
    ClassDef, Expr, ExprKind, Import, ImportPath, MetaData, Package, PackageItem, Param, Program,
    Stmt, StmtKind, TypeRef,
};
use ash_ids::Symbol;

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::def_bodies::{advanced_decl, emit_legacy_style_defs};
use super::defs::build_style_defs;
use super::embeds::{collect_embeds, collect_embeds_from_sheet, collect_imports, font_face_embeds};
use super::emit::{EmitOutput, Gen, fn_stmt, ident, member, var_stmt};
use super::ir::StyleDefIr;
use super::scaffold::embed_vars;
use ash_ast::as3::ast::Attrs;

/// Port of `StyleDef.vm`: `public class {class_name}` with
/// `init(fbs:IFlexModuleFactory)`. Flex 4 (`advanced`) emits one
/// `CSSStyleDeclaration` per selector with `defaultFactory` closures and
/// optional merged-style comparison; Flex 3 emits one merged declaration per
/// subject.
#[must_use]
pub fn emit_style_def_class(
    class_name: &str,
    sheet: &StyleSheet,
    opts: &CodegenOptions,
) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);
    // Resolved embeds render as var names in props, so collect from the
    // sheet values; unresolved embeds (none resolved) fall back to the
    // defs scan.
    let mut embeds = collect_embeds_from_sheet(sheet, None);
    if embeds.is_empty() {
        embeds = collect_embeds(&defs, None);
    }
    // Embed vars are declared in first-seen order (collection order,
    // with font-face embeds appended in first-seen order); each var
    // is initialized independently, so declaration order fixes only
    // trait slots, not behavior.
    embeds.extend(font_face_embeds(sheet));

    let mut items: Vec<PackageItem> = ["mx.core.IFlexModuleFactory"]
        .iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    if opts.advanced {
        for path in [
            "mx.core.mx_internal",
            "mx.styles.CSSCondition",
            "mx.styles.CSSSelector",
        ] {
            items.push(PackageItem::Import(Import::new(ImportPath::parse(path))));
        }
    }
    for path in ["mx.styles.CSSStyleDeclaration", "mx.styles.IStyleManager2"] {
        items.push(PackageItem::Import(Import::new(ImportPath::parse(path))));
    }
    if !opts.allow_duplicate_default_style_declarations {
        items.push(PackageItem::Import(Import::new(ImportPath::parse(
            "mx.utils.ObjectUtil",
        ))));
    }
    for import in &imports {
        items.push(PackageItem::Import(Import::new(ImportPath::parse(
            &import.path,
        ))));
    }

    let mut members = embed_vars(&embeds);
    let allow_dup = opts.allow_duplicate_default_style_declarations;
    let mut init_body: Vec<Stmt> = vec![var_stmt(
        "styleManager",
        Some("IStyleManager2"),
        Some(Expr::spanless(ExprKind::As {
            value: Box::new(Expr::call(
                member(ident("fbs"), "getImplementation"),
                vec![Expr::string("mx.styles::IStyleManager2")],
            )),
            ty: TypeRef::simple_spanless("IStyleManager2"),
        })),
        &[],
        Vec::new(),
    )];
    if opts.advanced {
        emit_advanced_style_defs(&defs, allow_dup, &mut init_body);
    } else {
        emit_legacy_style_defs(&defs, allow_dup, &mut init_body);
    }
    members.push(fn_stmt(
        "init",
        vec![
            Param::new(Symbol::intern("fbs"))
                .with_type(Some(TypeRef::simple_spanless("IFlexModuleFactory"))),
        ],
        Some("void"),
        &["public", "static"],
        Vec::new(),
        init_body,
    ));
    let class = ClassDef::new(Symbol::intern(class_name), members)
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_metadata(vec![MetaData::new("ExcludeClass", Vec::new())]);
    items.push(PackageItem::Stmt(Box::new(Stmt::new(StmtKind::Class(
        class,
    )))));
    let program = Program::new(vec![Package::new(None, items)], Vec::new());
    Gen::new().finish(&program)
}

fn emit_advanced_style_defs(defs: &[StyleDefIr], allow_dup: bool, body: &mut Vec<Stmt>) {
    let mut first = true;
    for def in defs {
        for decl in &def.declarations {
            if first {
                body.push(var_stmt(
                    "conditions",
                    Some("Array"),
                    Some(Expr::null()),
                    &[],
                    Vec::new(),
                ));
                body.push(var_stmt(
                    "condition",
                    Some("CSSCondition"),
                    Some(Expr::null()),
                    &[],
                    Vec::new(),
                ));
                body.push(var_stmt(
                    "selector",
                    Some("CSSSelector"),
                    Some(Expr::null()),
                    &[],
                    Vec::new(),
                ));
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
            advanced_decl(body, decl, allow_dup);
        }
    }
}
