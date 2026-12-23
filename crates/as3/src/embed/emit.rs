//! Embed asset-class emitter + source/symbol helpers.

use ash_ast::as3::ast::AssignOp;
use ash_ast::as3::ast::{
    Attrs, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, Import, ImportPath, MetaData,
    MetaItem, Package, PackageItem, Program, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

fn print_options() -> PrintOptions {
    PrintOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        max_width: 1_000_000,
        ..PrintOptions::default()
    }
}

fn package_program(package: &str, imports: &[String], class: Stmt) -> String {
    let mut items: Vec<PackageItem> = imports
        .iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    items.push(PackageItem::Stmt(Box::new(class)));
    let name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let program = Program::new(vec![Package::new(name, items)], Vec::new());
    print_program(&program, &print_options())
}

fn ctor(class: &str) -> Stmt {
    Stmt::new(StmtKind::Function(
        FunctionDef::new(
            Some(Symbol::intern(class)),
            FunctionSig::new(Vec::new(), None),
        )
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_statements(vec![Stmt::new(StmtKind::SuperCall {
            args: Vec::new(),
            span: ash_ast::as3::Span::ZERO,
        })]),
    ))
}

/// `EmbedClass.vm` emitter (AST construction): `[Embed]` params
/// in map order under `[ExcludeClass]`, then the public class
/// with one public var per extra prop. (The template's leading
/// blank lines are not reproduced; the generated text is
/// internal, never fingerprinted, so the spelling is free.)
#[must_use]
pub(crate) fn emit_embed_class(
    package: &str,
    embed_class: &str,
    base_class: &str,
    embed_map: &[(String, String)],
    embed_props: &[(String, String)],
) -> String {
    let mut members: Vec<Stmt> = vec![ctor(embed_class)];
    for (k, v) in embed_props {
        members.push(Stmt::new(StmtKind::Var(
            VarDef::new(
                false,
                vec![
                    VarBinding::new(Symbol::intern(k))
                        .with_type(Some(TypeRef::from_printed_spanless(v))),
                ],
            )
            .with_attrs(Attrs::from_strs(&["public"])),
        )));
    }
    let meta_items: Vec<MetaItem> = embed_map
        .iter()
        .map(|(k, v)| MetaItem::key_value(k.as_str(), v.clone()))
        .collect();
    let class = ClassDef::new(Symbol::intern(embed_class), members)
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_base(Some(TypeRef::from_printed_spanless(base_class)))
        .with_metadata(vec![
            MetaData::new("ExcludeClass", Vec::new()),
            MetaData::new("Embed", meta_items),
        ]);
    package_program(
        package,
        &[base_class.to_string()],
        Stmt::new(StmtKind::Class(class)),
    )
}

/// `PBJTranscoder.generateSource`: the `Shader` subclass source (the
/// `ByteArray` subclass rides as a second generated unit).
#[must_use]
pub(crate) fn emit_pbj_shader_class(
    package: &str,
    embed_class: &str,
    byte_array_class: &str,
) -> String {
    let mut imports: Vec<String> = vec![
        "flash.display.Shader".to_string(),
        "flash.utils.ByteArray".to_string(),
        "mx.core.IFlexAsset".to_string(),
    ];
    if !package.is_empty() {
        imports.push(byte_array_class.to_string());
    }
    let ctor_stmt = Stmt::new(StmtKind::Function(
        FunctionDef::new(
            Some(Symbol::intern(embed_class)),
            FunctionSig::new(Vec::new(), None),
        )
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_statements(vec![
            Stmt::new(StmtKind::SuperCall {
                args: Vec::new(),
                span: ash_ast::as3::Span::ZERO,
            }),
            Stmt::new(StmtKind::Expr(Expr::spanless(ExprKind::Assign {
                op: AssignOp::Eq,
                target: Box::new(Expr::ident(Symbol::intern("byteCode"))),
                value: Box::new(Expr::spanless(ExprKind::New {
                    callee: Box::new(Expr::dotted(byte_array_class)),
                    args: Vec::new(),
                })),
            }))),
        ]),
    ));
    let class = ClassDef::new(Symbol::intern(embed_class), vec![ctor_stmt])
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_base(Some(TypeRef::simple_spanless("Shader")))
        .with_interfaces(vec![TypeRef::simple_spanless("IFlexAsset")]);
    package_program(package, &imports, Stmt::new(StmtKind::Class(class)))
}

/// Splits `source#symbol` like `EmbedEvaluator.getMetaDataValues`.
pub(crate) fn split_symbol(source: &str) -> (String, Option<String>) {
    match source.split_once('#') {
        Some((s, sym)) => (s.to_string(), Some(sym.to_string())),
        None => (source.to_string(), None),
    }
}

/// `PBJTranscoder` generated units: the `Shader` subclass plus its
/// `ByteArray` subclass (`<Class>ByteArray`) carrier.
#[must_use]
pub(crate) fn pbj_generated_sources(
    package: &str,
    qualified: &str,
    asset_short: &str,
    base: &str,
    ordered: &[(String, String)],
) -> Vec<(String, String)> {
    let byte_short = format!("{asset_short}ByteArray");
    let byte_qualified = if package.is_empty() {
        byte_short.clone()
    } else {
        format!("{package}.{byte_short}")
    };
    vec![
        (
            qualified.to_string(),
            emit_pbj_shader_class(package, asset_short, &byte_qualified),
        ),
        (
            byte_qualified,
            emit_embed_class(package, &byte_short, base, ordered, &[]),
        ),
    ]
}

/// Source-less `[Embed]` initializer handling (see the parse2 call site
/// for the Java rationale). The `Class` initializer names the carrier
/// qualified (`pkg.Carrier`): Java resolves the generated class
/// reference in the containing class's package, and a bare short name
/// lowers to the public namespace when the carrier is a separate unit.
pub(crate) fn apply_source_less_initializer(
    var: &mut crate::ast::VarDef,
    embed_map: &[(String, String)],
    asset_short: &str,
    qualified: &str,
) -> bool {
    let source_less = embed_map
        .iter()
        .any(|(k, _)| matches!(k.as_str(), "skinClass" | "systemFont" | "fontFamily"));
    if !source_less {
        return false;
    }
    if var.ty == "Class" {
        var.initializer = Some(qualified.to_string());
    } else if var.ty == "String" {
        var.initializer = Some(format!("\"{asset_short}\""));
    }
    true
}

/// Recorded `systemFont` embed: generic FontAsset carrier plus the
/// asset entry (empty `source` marker; the driver resolves the
/// installed face and rewrites `source=`).
#[must_use]
pub(crate) fn system_font_asset(
    package: &str,
    qualified: &str,
    asset_short: &str,
    embed_map: &[(String, String)],
) -> (String, super::EmbedAsset) {
    let kind = super::DefineKind::Font;
    let base = kind.generated_base();
    let code = emit_embed_class(package, asset_short, base, embed_map, &[]);
    let asset = super::EmbedAsset {
        asset_class: qualified.to_string(),
        package: package.to_string(),
        source: String::new(),
        symbol: None,
        kind,
        embed_map: embed_map.to_vec(),
        css_embed: false,
        font_embed: false,
    };
    (code, asset)
}
