//! The Sprite-factory loader shape (`CompcPreLink.codegenRootClass`
//! port) and the shared loader import block, built as genco-as3
//! tokens (FLEX-231). Security wrappers live in `loader_security`.

use genco::quote;
use genco_as3::helpers::{
    ClassItem, ExpressionStatementItem, FunctionItem, ImportDirectiveItem, MetadataItem,
    PackageItem, Parameter, ReturnItem, SuperCallItem,
};

use super::super::genco_render::{Tokens, blank_line, doc_comment, line, raw, render, seq};
use super::LoaderData;

/// Fixed import block shared by the loader shapes
/// (`codegenImports`, `PreLink.java:2035-2098`), in reference order.
/// `base` is the loader superclass import (last of the fixed block).
pub(super) fn loader_imports(data: &LoaderData, base: &str) -> Vec<ImportDirectiveItem> {
    fn push(imports: &mut Vec<ImportDirectiveItem>, name: &str) {
        imports.push(ImportDirectiveItem::new(name));
    }
    let mut imports: Vec<ImportDirectiveItem> = Vec::new();
    // `codegenEventImport` (PreLink.java:2140-2151): only a library
    // compile with fonts emits the leading Event import (no semicolon).
    if data.is_library && !data.fonts.is_empty() {
        imports.push(ImportDirectiveItem::new_unterminated("flash.events.Event"));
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
    imports.push(ImportDirectiveItem::new_unterminated(
        "flash.system.Security",
    ));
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
    let mut members = Tokens::new();
    // Constructor (`PreLink.java:1864-1874`): compatibility call,
    // `super()`, and the fonts-gated RSL-complete listener
    // (`codegenAddRslCompleteListener`, `PreLink.java:2293-2305`).
    let mut ctor_body: Vec<Tokens> = Vec::new();
    if let Some(stmt) = super::compatibility_statement(data) {
        ctor_body.push(stmt);
    }
    ctor_body.push(ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[])));
    if data.is_library && !data.fonts.is_empty() {
        ctor_body.push(
            quote!(this.root.loaderInfo.addEventListener(Event.COMPLETE, RSLRootCompleteListener);),
        );
    }
    line(
        &mut members,
        FunctionItem::tokens("public", &data.class_name, &[], None, &seq(&ctor_body)),
    );
    // `callInContext` (PreLink.java:1880-1888): no `override` because
    // isLibraryCompile is true (CompcPreLink.java:393).
    blank_line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "callInContext",
            &[
                Parameter {
                    name: "fn",
                    ty: Some("Function"),
                    default: None,
                },
                Parameter {
                    name: "thisArg",
                    ty: Some("Object"),
                    default: None,
                },
                Parameter {
                    name: "argArray",
                    ty: Some("Array"),
                    default: None,
                },
                Parameter {
                    name: "returns",
                    ty: Some("Boolean"),
                    default: Some("true"),
                },
            ],
            Some("*"),
            &super::call_in_context_body(),
        ),
    );
    // `codegenAddPreloadedRSLStub` (PreLink.java:2600-2619).
    blank_line(&mut members, stub_comment());
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "addPreloadedRSL",
            &[
                Parameter {
                    name: "loaderInfo",
                    ty: Some("LoaderInfo"),
                    default: None,
                },
                Parameter {
                    name: "rsl",
                    ty: Some("Vector.<RSLData>"),
                    default: None,
                },
            ],
            Some("void"),
            &Tokens::new(),
        ),
    );
    // `codegenGetRegisterImplementationStubs` (PreLink.java:2561-2589).
    blank_line(&mut members, stub_comment());
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "getImplementation",
            &[Parameter {
                name: "interfaceName",
                ty: Some("String"),
                default: None,
            }],
            Some("Object"),
            &ReturnItem::tokens(Some(&quote!(null))),
        ),
    );
    blank_line(&mut members, stub_comment());
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "registerImplementation",
            &[
                Parameter {
                    name: "interfaceName",
                    ty: Some("String"),
                    default: None,
                },
                Parameter {
                    name: "impl",
                    ty: Some("Object"),
                    default: None,
                },
            ],
            Some("void"),
            &Tokens::new(),
        ),
    );
    // `create()` (PreLink.java:1891-1905): no `override`, and
    // `codegenCreateApply` (PreLink.java:1988-2001) is empty for a
    // library compile. The `mainClassName` var carries no semicolon
    // in the template (`PreLink.java:2003-2015` arm).
    blank_line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "create",
            &[Parameter {
                name: "... params",
                ty: None,
                default: None,
            }],
            Some("Object"),
            &super::create_body(
                data,
                quote!(var mainClassName:String = String(params[0])),
                false,
            ),
        ),
    );
    // `info()` (PreLink.java:1907-1924): no `override` for a library
    // compile; `codegenInfo` holds only currentDomain and fonts.
    blank_line(&mut members, super::info::sprite_info(data));
    // `codegenRSLSecurityWrapper` (PreLink.java:2525-2550).
    for method in ["allowDomain", "allowInsecureDomain"] {
        let mut comment = Tokens::new();
        comment.append(raw("/*\n    *  Calls Security."));
        comment.append(raw(method));
        comment.append(raw(
            "() for the SWF associated with this RSL\n    *  @param a list of domains to trust. This parameter is passed to Security.",
        ));
        comment.append(raw(method));
        comment.append(raw("().\n    */"));
        blank_line(&mut members, comment);
        let member = format!("{method}InRSL");
        blank_line(
            &mut members,
            FunctionItem::tokens(
                "public",
                &member,
                &[Parameter {
                    name: "... domains",
                    ty: None,
                    default: None,
                }],
                Some("void"),
                &quote!(Security.$method.apply(null, domains);),
            ),
        );
    }
    // `codegenModuleFactorySecurityWrapper` stubs
    // (PreLink.java:2342-2351,2458-2517).
    for prop in ["allowDomainsInNewRSLs", "allowInsecureDomainsInNewRSLs"] {
        blank_line(&mut members, stub_comment());
        line(
            &mut members,
            FunctionItem::getter_tokens(
                "public",
                prop,
                Some("Boolean"),
                &ReturnItem::tokens(Some(&quote!(false))),
            ),
        );
        blank_line(&mut members, stub_comment());
        line(
            &mut members,
            FunctionItem::setter_tokens(
                "public",
                prop,
                &Parameter {
                    name: "value",
                    ty: Some("Boolean"),
                    default: None,
                },
                Some("void"),
                &Tokens::new(),
            ),
        );
    }
    blank_line(&mut members, stub_comment());
    line(
        &mut members,
        FunctionItem::getter_tokens(
            "public",
            "preloadedRSLs",
            Some("Dictionary"),
            &ReturnItem::tokens(Some(&quote!(null))),
        ),
    );
    blank_line(&mut members, stub_comment());
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "allowDomain",
            &[Parameter {
                name: "... domains",
                ty: None,
                default: None,
            }],
            Some("void"),
            &Tokens::new(),
        ),
    );
    blank_line(&mut members, doc_comment(&["@private", "Stub for RSL", ""]));
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "allowInsecureDomain",
            &[Parameter {
                name: "... domains",
                ty: None,
                default: None,
            }],
            Some("void"),
            &Tokens::new(),
        ),
    );
    // `codegenRslCompleteListener` (PreLink.java:2316-2332): the same
    // library-with-fonts gate as the registration above. The
    // registerFonts call carries no semicolon in the template.
    if data.is_library && !data.fonts.is_empty() {
        blank_line(
            &mut members,
            FunctionItem::tokens(
                "private",
                "RSLRootCompleteListener",
                &[Parameter {
                    name: "event",
                    ty: Some("Event"),
                    default: None,
                }],
                Some("void"),
                &seq(&[
                    quote!(EmbeddedFontRegistry.registerFonts(info()["fonts"], this)),
                    quote!(this.root.removeEventListener(Event.COMPLETE, RSLRootCompleteListener);),
                ]),
            ),
        );
    }
    let class = ClassItem::tokens(
        "public",
        &data.class_name,
        Some("flash.display.Sprite"),
        &["IFlexModuleFactory", "ISWFContext"],
        &members,
    );
    let body = MetadataItem::tokens("ExcludeClass", &[], &class);
    let imports = loader_imports(data, "flash.display.Sprite");
    render(&PackageItem::tokens_with_directives("", &imports, &body))
}
