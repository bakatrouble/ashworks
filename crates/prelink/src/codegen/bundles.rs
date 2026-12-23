//! `_CompiledResourceBundleInfo` / `GeneratedResourceModule`
//! emission (`I18nUtils.codegenCompiledResourceBundleInfo` /
//! `codegenResourceModule` ports), built as ASTs
//! (Java file:line citations at the reference arms).

use std::path::PathBuf;

use ash_ast::as3::ast::{Expr, ExprKind, Stmt, StmtKind, TypeRef};

use super::emit::{
    assign, block, call_stmt, class_stmt, fn_stmt, getter_stmt, ident, if_block, index_expr,
    member, metadata, new_call, package_program, quoted, render_program, ret, super_call, var_stmt,
};
use super::maybe_keep_generated;
use super::{BUNDLE_INFO_CLASS, PreLinkConfig};
use ash_ast::as3::ast::Attrs;
use ash_ast::as3::ast::BinOp;
use ash_ast::as3::ast::ForInit;
use ash_ast::as3::ast::FunctionDef;
use ash_ast::as3::ast::FunctionSig;
use ash_ast::as3::ast::MetaData;
use ash_ast::as3::ast::MetaItem;
use ash_ast::as3::ast::UnOp;
use ash_ast::as3::ast::VarBinding;
use ash_ast::as3::ast::VarDef;

fn string_array(values: &[String]) -> Expr {
    Expr::spanless(ExprKind::Array(values.iter().map(|v| quoted(v)).collect()))
}

/// `_CompiledResourceBundleInfo` (exact port of
/// `I18nUtils.codegenCompiledResourceBundleInfo`).
#[must_use]
pub fn emit_resource_bundle_info(locales: &[String], bundles: &[String]) -> String {
    // The `/* of String */` comment tail on the reference getters
    // rides the raw type text.
    let getter = |name: &str, values: &[String]| {
        Stmt::new(StmtKind::Function(
            FunctionDef::new_getter(
                ash_ids::Symbol::intern(name),
                FunctionSig::new(
                    Vec::new(),
                    Some(TypeRef::raw_spanless("Array /* of String */")),
                ),
            )
            .with_attrs(Attrs::from_strs(&["public", "static"]))
            .with_statements(vec![ret(Some(string_array(values)))]),
        ))
    };
    let class = class_stmt(
        BUNDLE_INFO_CLASS,
        None,
        &[],
        &["public"],
        vec![metadata("ExcludeClass", Vec::new())],
        vec![
            getter("compiledLocales", locales),
            getter("compiledResourceBundleNames", bundles),
        ],
    );
    render_program(&package_program(None, &[], vec![class]))
}

/// Inputs to [`emit_resource_module`].
#[derive(Debug, Clone)]
pub struct ResourceModuleData {
    pub class_name: String,
    pub locales: Vec<String>,
    pub bundles: Vec<String>,
}

fn bundle_loop_stmts() -> Vec<Stmt> {
    vec![
        var_stmt(
            "resourceBundleClass",
            Some("Class"),
            Some(Expr::spanless(ExprKind::As {
                value: Box::new(Expr::call(
                    ident("getDefinitionByName"),
                    vec![index_expr(ident("resourceBundleClassNames"), ident("i"))],
                )),
                ty: TypeRef::simple_spanless("Class"),
            })),
            &[],
            Vec::new(),
        ),
        var_stmt(
            "resourceBundle",
            Some("ResourceBundle"),
            Some(new_call(ident("resourceBundleClass"), Vec::new())),
            &[],
            Vec::new(),
        ),
        call_stmt(
            member(ident("_resourceBundles"), "push"),
            vec![ident("resourceBundle")],
        ),
    ]
}

fn resource_bundles_stmts() -> Vec<Stmt> {
    vec![
        if_block(
            Expr::spanless(ExprKind::Unary {
                op: UnOp::Not,
                operand: Box::new(ident("_resourceBundles")),
            }),
            vec![
                assign(
                    ident("_resourceBundles"),
                    Expr::spanless(ExprKind::Array(Vec::new())),
                ),
                var_stmt(
                    "n",
                    Some("int"),
                    Some(member(ident("resourceBundleClassNames"), "length")),
                    &[],
                    Vec::new(),
                ),
                Stmt::new(StmtKind::For {
                    init: Some(ForInit::Var(VarDef::new(
                        false,
                        vec![
                            VarBinding::new(ash_ids::Symbol::intern("i"))
                                .with_type(Some(TypeRef::simple_spanless("int")))
                                .with_init(Some(Expr::number("0"))),
                        ],
                    ))),
                    cond: Some(Expr::spanless(ExprKind::Binary {
                        op: BinOp::Lt,
                        left: Box::new(ident("i")),
                        right: Box::new(ident("n")),
                    })),
                    step: Some(Expr::spanless(ExprKind::Unary {
                        op: UnOp::PostInc,
                        operand: Box::new(ident("i")),
                    })),
                    body: Box::new(block(bundle_loop_stmts())),
                }),
            ],
        ),
        ret(Some(ident("_resourceBundles"))),
    ]
}

/// The `GeneratedResourceModule` class for `-include-resource-bundles`
/// (structural port of `I18nUtils.codegenResourceModule`: a `ModuleBase`
/// implementing `IResourceModule` that instantiates each compiled bundle
/// class by name). The Java name carries a temp-file counter
/// (`GeneratedResourceModule123`); ours is deterministic.
#[must_use]
pub fn emit_resource_module(data: &ResourceModuleData) -> String {
    let mut class_names: Vec<String> = Vec::new();
    for bundle in &data.bundles {
        for locale in &data.locales {
            class_names.push(format!("{locale}${bundle}_properties"));
        }
    }
    let ctor = fn_stmt(
        &data.class_name,
        Vec::new(),
        None,
        &["public"],
        Vec::new(),
        vec![super_call(Vec::new())],
    );
    let getter_body = resource_bundles_stmts();
    let members: Vec<Stmt> = vec![
        var_stmt(
            "resourceBundleClassNames",
            Some("Array"),
            Some(string_array(&class_names)),
            &["private", "static"],
            Vec::new(),
        ),
        ctor,
        var_stmt(
            "_resourceBundles",
            Some("Array"),
            None,
            &["private"],
            Vec::new(),
        ),
        getter_stmt("resourceBundles", Some("Array"), &["public"], getter_body),
    ];
    let interfaces: Vec<&str> = vec!["IResourceModule"];
    // `[ResourceBundle("…")]` per bundle, outermost first
    // (`I18nUtils.codegenResourceModule` metadata lines): the
    // printer emits the metadata list in order, so bundle order.
    let mut class_metadata: Vec<MetaData> = Vec::new();
    for bundle in &data.bundles {
        class_metadata.push(metadata(
            "ResourceBundle",
            vec![MetaItem::positional(bundle.clone())],
        ));
    }
    let class = class_stmt(
        &data.class_name,
        Some("ModuleBase"),
        &interfaces,
        &["public"],
        class_metadata,
        members,
    );
    let directives: Vec<String> = [
        "flash.utils.getDefinitionByName",
        "mx.modules.ModuleBase",
        "mx.resources.IResourceModule",
        "mx.resources.ResourceBundle",
    ]
    .iter()
    .copied()
    .map(ToString::to_string)
    .collect();
    render_program(&package_program(None, &directives, vec![class]))
}

/// Write kept sources when the config asks (mirrors the `keepGenerated…`
/// call sites: FlexInit / loader / bundle-info through `saveGenerated`,
/// styles / watcher straight to the generated directory).
#[must_use]
pub fn keep_generated_sources(
    config: &PreLinkConfig,
    emitted: &[(&str, bool, &str)],
) -> Vec<PathBuf> {
    emitted
        .iter()
        .filter_map(|(name, renamed, code)| maybe_keep_generated(config, name, *renamed, code))
        .collect()
}
