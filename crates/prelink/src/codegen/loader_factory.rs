//! The Sprite-factory loader shape (`CompcPreLink.codegenRootClass`
//! port) and the shared loader import block, built as ASTs. Security wrappers live in `loader_security`.

use ash_ast::as3::ast::{Expr, ExprKind, Param, Stmt, StmtKind, TypeRef};
use ash_ids::Symbol;

use super::super::emit::{
    call_stmt, class_stmt, comment_stmt, doc_comment, fn_stmt, getter_stmt, ident, index_expr,
    member, metadata, package_program, quoted, render_program, ret, super_call, var_stmt,
};
use super::LoaderData;
use ash_ast::as3::ast::Attrs;
use ash_ast::as3::ast::FunctionDef;
use ash_ast::as3::ast::FunctionSig;

/// Fixed import block shared by the loader shapes
/// (`codegenImports`, `PreLink.java:2035-2098`), in reference order.
/// `base` is the loader superclass import (last of the fixed block).
pub(super) fn loader_imports(data: &LoaderData, base: &str) -> Vec<String> {
    fn push(imports: &mut Vec<String>, name: &str) {
        imports.push(name.to_string());
    }
    let mut imports: Vec<String> = Vec::new();
    // `codegenEventImport` (PreLink.java:2140-2151): only a library
    // compile with fonts emits the leading Event import (no semicolon).
    if data.is_library && !data.fonts.is_empty() {
        imports.push("flash.events.Event".to_string());
    }
    for name in [
        "flash.display.LoaderInfo",
        "flash.text.Font",
        "flash.text.TextFormat",
        "flash.text.engine.TextBlock",
        "flash.text.engine.TextLine",
        "flash.system.ApplicationDomain",
    ] {
        push(&mut imports, name);
    }
    // No semicolon in the reference template (`PreLink.java:2050`).
    imports.push("flash.system.Security".to_string());
    for name in [
        "flash.utils.Dictionary",
        "flash.utils.getDefinitionByName",
        "flashx.textLayout.compose.ISWFContext",
        "mx.core.IFlexModule",
        "mx.core.IFlexModuleFactory",
    ] {
        push(&mut imports, name);
    }
    if !data.fonts.is_empty() {
        push(&mut imports, "mx.core.EmbeddedFontRegistry");
        push(&mut imports, "mx.core.Singleton");
    }
    push(&mut imports, "mx.core.RSLData");
    push(&mut imports, "mx.events.RSLEvent");
    // `FlexVersion` import when the compatibility string is set, even
    // at the current version (PreLink.java:2060-2063).
    if data.compatibility_version.is_some() {
        push(&mut imports, "mx.core.FlexVersion");
    }
    // Unqualified type selectors flip the runtime default
    // (PreLink.java:2065-2070).
    if !data.qualified_type_selectors {
        push(&mut imports, "mx.styles.StyleManager");
        push(&mut imports, "mx.core.mx_internal");
    }
    push(&mut imports, base);
    if let Some(dpi) = &data.runtime_dpi_provider_import {
        push(&mut imports, dpi);
    }
    if let Some(preloader) = &data.preloader_import {
        push(&mut imports, preloader);
    }
    // `splashScreenImage` class import (PreLink.java:2088-2094);
    // suppressed when the attribute was `@Embed`-valued.
    if data.splash_screen_image_embed_name.is_none()
        && let Some(splash) = &data.splash_screen_image
    {
        push(&mut imports, splash);
    }
    imports
}

/// The library/SWC root factory of `CompcPreLink.codegenRootClass`
/// when the compiled units carry fonts (`CompcPreLink.java:367-393`).
/// Java calls `PreLink.codegenModuleFactory("flash.display.Sprite",
/// rootName, null, null, null, null, null, null, null, fonts, null,
/// null, null, null, configuration, null, swcContext, true)`
/// (`CompcPreLink.java:376-393`), so every rule below is the matching
/// arm of `PreLink.codegenModuleFactory` (`PreLink.java:1834-1933`)
/// for `isLibraryCompile=true`, `hasFonts=true` and those null
/// arguments: the arms for a top-level class, root attributes, RSLs,
/// mixins, frames, locales and bundles are absent by that call, not
/// stubbed out.
#[expect(
    clippy::too_many_lines,
    reason = "flat codegenModuleFactory template walk (single emission sequence)"
)]
pub(super) fn emit_sprite_factory(data: &LoaderData) -> String {
    let stub_comment = || doc_comment(&["@private", "Stub for RSL"]);
    let mut members: Vec<Stmt> = Vec::new();
    // Constructor (`PreLink.java:1864-1874`): compatibility call,
    // `super()`, and the fonts-gated RSL-complete listener
    // (`codegenAddRslCompleteListener`, `PreLink.java:2293-2305`).
    let mut ctor_body: Vec<Stmt> = Vec::new();
    if let Some(stmt) = super::compatibility_statement(data) {
        ctor_body.push(stmt);
    }
    ctor_body.push(super_call(Vec::new()));
    if data.is_library && !data.fonts.is_empty() {
        ctor_body.push(call_stmt(
            member(
                member(member(Expr::spanless(ExprKind::This), "root"), "loaderInfo"),
                "addEventListener",
            ),
            vec![
                Expr::dotted("Event.COMPLETE"),
                ident("RSLRootCompleteListener"),
            ],
        ));
    }
    members.push(fn_stmt(
        &data.class_name,
        Vec::new(),
        None,
        &["public"],
        Vec::new(),
        ctor_body,
    ));
    // `callInContext` (PreLink.java:1880-1888): no `override` because
    // isLibraryCompile is true (CompcPreLink.java:393).
    members.push(fn_stmt(
        "callInContext",
        super::call_in_context_params(),
        Some("*"),
        &["public"],
        Vec::new(),
        super::call_in_context_stmts(),
    ));
    // `codegenAddPreloadedRSLStub` (PreLink.java:2600-2619).
    members.push(stub_comment());
    members.push(fn_stmt(
        "addPreloadedRSL",
        vec![
            Param::new(Symbol::intern("loaderInfo"))
                .with_type(Some(TypeRef::simple_spanless("LoaderInfo"))),
            Param::new(Symbol::intern("rsl"))
                .with_type(Some(TypeRef::from_printed_spanless("Vector.<RSLData>"))),
        ],
        Some("void"),
        &["public"],
        Vec::new(),
        Vec::new(),
    ));
    // `codegenGetRegisterImplementationStubs` (PreLink.java:2561-2589).
    members.push(stub_comment());
    members.push(fn_stmt(
        "getImplementation",
        vec![
            Param::new(Symbol::intern("interfaceName"))
                .with_type(Some(TypeRef::simple_spanless("String"))),
        ],
        Some("Object"),
        &["public"],
        Vec::new(),
        vec![ret(Some(Expr::null()))],
    ));
    members.push(stub_comment());
    members.push(fn_stmt(
        "registerImplementation",
        vec![
            Param::new(Symbol::intern("interfaceName"))
                .with_type(Some(TypeRef::simple_spanless("String"))),
            Param::new(Symbol::intern("impl")).with_type(Some(TypeRef::simple_spanless("Object"))),
        ],
        Some("void"),
        &["public"],
        Vec::new(),
        Vec::new(),
    ));
    // `create()` (PreLink.java:1891-1905): no `override`, and
    // `codegenCreateApply` (PreLink.java:1988-2001) is empty for a
    // library compile.
    members.push(fn_stmt(
        "create",
        vec![Param::new(Symbol::intern("... params"))],
        Some("Object"),
        &["public"],
        Vec::new(),
        super::loader_create_stmts(
            data,
            var_stmt(
                "mainClassName",
                Some("String"),
                Some(Expr::call(
                    ident("String"),
                    vec![index_expr(ident("params"), Expr::number("0"))],
                )),
                &[],
                Vec::new(),
            ),
            false,
        ),
    ));
    // `info()` (PreLink.java:1907-1924): no `override` for a library
    // compile; `codegenInfo` holds only currentDomain and fonts.
    members.extend(super::info::sprite_info(data));
    // `codegenRSLSecurityWrapper` (PreLink.java:2525-2550).
    for method in ["allowDomain", "allowInsecureDomain"] {
        members.push(comment_stmt(&format!(
            "/*\n    *  Calls Security.{method}() for the SWF associated with this RSL\n    *  @param a list of domains to trust. This parameter is passed to Security.{method}().\n    */"
        )));
        let member_name = format!("{method}InRSL");
        members.push(fn_stmt(
            &member_name,
            vec![Param::new(Symbol::intern("... domains"))],
            Some("void"),
            &["public"],
            Vec::new(),
            vec![call_stmt(
                member(member(ident("Security"), method), "apply"),
                vec![Expr::null(), ident("domains")],
            )],
        ));
    }
    // `codegenModuleFactorySecurityWrapper` stubs
    // (PreLink.java:2342-2351,2458-2517).
    for prop in ["allowDomainsInNewRSLs", "allowInsecureDomainsInNewRSLs"] {
        members.push(stub_comment());
        members.push(getter_stmt(
            prop,
            Some("Boolean"),
            &["public"],
            vec![ret(Some(Expr::boolean(false)))],
        ));
        members.push(stub_comment());
        members.push(setter_stmt(prop));
    }
    members.push(stub_comment());
    members.push(getter_stmt(
        "preloadedRSLs",
        Some("Dictionary"),
        &["public"],
        vec![ret(Some(Expr::null()))],
    ));
    members.push(stub_comment());
    members.push(fn_stmt(
        "allowDomain",
        vec![Param::new(Symbol::intern("... domains"))],
        Some("void"),
        &["public"],
        Vec::new(),
        Vec::new(),
    ));
    members.push(doc_comment(&["@private", "Stub for RSL", ""]));
    members.push(fn_stmt(
        "allowInsecureDomain",
        vec![Param::new(Symbol::intern("... domains"))],
        Some("void"),
        &["public"],
        Vec::new(),
        Vec::new(),
    ));
    // `codegenRslCompleteListener` (PreLink.java:2316-2332): the same
    // library-with-fonts gate as the registration above.
    if data.is_library && !data.fonts.is_empty() {
        members.push(fn_stmt(
            "RSLRootCompleteListener",
            vec![
                Param::new(Symbol::intern("event"))
                    .with_type(Some(TypeRef::simple_spanless("Event"))),
            ],
            Some("void"),
            &["private"],
            Vec::new(),
            vec![
                call_stmt(
                    member(ident("EmbeddedFontRegistry"), "registerFonts"),
                    vec![
                        index_expr(Expr::call(ident("info"), Vec::new()), quoted("fonts")),
                        Expr::spanless(ExprKind::This),
                    ],
                ),
                call_stmt(
                    member(
                        member(Expr::spanless(ExprKind::This), "root"),
                        "removeEventListener",
                    ),
                    vec![
                        Expr::dotted("Event.COMPLETE"),
                        ident("RSLRootCompleteListener"),
                    ],
                ),
            ],
        ));
    }
    let class = class_stmt(
        &data.class_name,
        Some("flash.display.Sprite"),
        &["IFlexModuleFactory", "ISWFContext"],
        &["public"],
        vec![metadata("ExcludeClass", Vec::new())],
        members,
    );
    let imports = loader_imports(data, "flash.display.Sprite");
    render_program(&package_program(None, &imports, vec![class]))
}

fn setter_stmt(prop: &str) -> Stmt {
    let def = FunctionDef::new_setter(
        Symbol::intern(prop),
        FunctionSig::new(
            vec![
                Param::new(Symbol::intern("value"))
                    .with_type(Some(TypeRef::simple_spanless("Boolean"))),
            ],
            Some(TypeRef::void_spanless()),
        ),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(Vec::new());
    Stmt::new(StmtKind::Function(def))
}
