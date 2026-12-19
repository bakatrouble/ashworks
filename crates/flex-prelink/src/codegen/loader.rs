//! The SystemManager / FlexModuleFactory loader subclass
//! (`codegenModuleFactory` port), built as genco-as3 tokens
//! (FLEX-231).

use genco::quote;
use genco_as3::helpers::{
    ClassItem, CommentItem, ExpressionStatementItem, FunctionItem, IfItem, IfStatementItem,
    ImportDirectiveItem, MetadataItem, PackageItem, Parameter, ReturnItem, SuperCallItem,
    VariableItem,
};

use super::FrameInfo;
use super::genco_render::{Tokens, blank_line, line, quoted, raw, render, seq};

/// Which loader base the factory emitter targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaderKind {
    /// Application roots: `extends mx.managers.SystemManager`.
    SystemManager,
    /// Module / CSS roots: `extends mx.core.FlexModuleFactory`.
    ModuleFactory,
    /// Library (SWC) roots with fonts: `extends flash.display.Sprite`
    /// with its own create/callInContext stubs
    /// (`CompcPreLink.codegenRootClass` shape).
    SpriteFactory,
    /// A factory class named by `[Frame(factoryClass=…)]` metadata
    /// (Java `TypeTable.getLoaderClass`): the loader extends it
    /// verbatim.
    Named(String),
}

impl LoaderKind {
    fn base(&self) -> std::borrow::Cow<'_, str> {
        match self {
            LoaderKind::SystemManager => "mx.managers.SystemManager".into(),
            LoaderKind::ModuleFactory => "mx.core.FlexModuleFactory".into(),
            LoaderKind::SpriteFactory => "flash.display.Sprite".into(),
            LoaderKind::Named(name) => name.as_str().into(),
        }
    }
}

/// Inputs to [`emit_loader`].
#[derive(Debug, Clone)]
pub struct LoaderData {
    pub class_name: String,
    pub kind: LoaderKind,
    pub main_class: String,
    pub mixins: Vec<String>,
    pub locales: Vec<String>,
    pub resource_bundles: Vec<String>,
    /// `@font-face` declarations (empty omits the embedded-font block:
    /// registry imports, `create()` registration, `info()` fonts entry).
    pub fonts: Vec<flex_mxml::r#gen::FontFaceInfo>,
    pub frames: Vec<FrameInfo>,
    /// `preloader` info value (`None` omits the key — the CSS-factory
    /// shape: Java puts the entry only when root attributes exist).
    pub preloader: Option<String>,
    /// Preloader class import (Java imports it whenever a preloader
    /// class resolves — the default even for CSS factories, whose
    /// `info()` carries no `preloader` entry).
    pub preloader_import: Option<String>,
    /// `runtimeDPIProvider` root-attribute class import (Java order:
    /// after the base import, before the preloader import).
    pub runtime_dpi_provider_import: Option<String>,
    /// Class-valued `splashScreenImage` root-attribute import (Java
    /// order: after the preloader import,
    /// `PreLink.codegenImports`, `PreLink.java:2088-2094`).
    pub splash_screen_image: Option<String>,
    /// `@Embed(…)`-valued `splashScreenImage` carrier prop name:
    /// `info()` carries it unquoted (`PreLink.java:2219-2220`) and
    /// the class import above is suppressed (`:2088-2094`).
    pub splash_screen_image_embed_name: Option<String>,
    /// `AtEmbed.codegenEmbedVar()` text emitted on the loader class
    /// after `create()` (`PreLink.java:1906,2153-2160`).
    pub splash_screen_image_embed_var: Option<String>,
    /// `qualifiedTypeSelectors` (compatibility >= 4.0): when false,
    /// Java imports `mx.styles.StyleManager` + `mx.core.mx_internal`
    /// after the FlexVersion import, before the base import.
    pub qualified_type_selectors: bool,
    /// Library (SWC) compilation: with fonts present, Java emits a
    /// leading `import flash.events.Event` (no semicolon).
    pub is_library: bool,
    pub compatibility_version: Option<String>,
    /// Required (contributing) RSL URL groups for `info()` `cdRsls`
    /// (one inner list per SWC, load order).
    pub cd_rsls: Vec<Vec<super::LoaderRsl>>,
    /// Unused RSL URL groups for `info()` `placeholderRsls`.
    pub placeholder_rsls: Vec<Vec<super::LoaderRsl>>,
    /// Bare `-runtime-shared-libraries` URLs for the trailing `rsls`
    /// info entry (`{url: "…", size: -1}` objects).
    pub rsls: Vec<String>,
    /// Root application-default attributes (`info()` string entries).
    pub defaults: super::LoaderDefaults,
}

#[path = "loader_factory.rs"]
mod factory;
#[path = "loader_info.rs"]
mod info;
#[path = "loader_security.rs"]
mod security;

/// `codegenCompatibilityCall` statement (`PreLink.java:1810-1825`):
/// empty for an unset or current compatibility version.
pub(super) fn compatibility_statement(data: &LoaderData) -> Option<Tokens> {
    super::compatibility_assignment(data.compatibility_version.as_deref()).map(|version| {
        let version = quoted(version);
        quote!(FlexVersion.compatibilityVersionString = $version;)
    })
}

/// Shared `callInContext` body (`PreLink.java:1880-1888`).
pub(super) fn call_in_context_body() -> Tokens {
    IfStatementItem::tokens(
        &quote!(returns),
        &ReturnItem::tokens(Some(&quote!(fn.apply(thisArg, argArray)))),
        Some(&ExpressionStatementItem::tokens(&quote!(
            fn.apply(thisArg, argArray)
        ))),
    )
}

/// Shared `create()` body (`PreLink.java:1891-1905`): the
/// `mainClassName` declaration differs between the application and
/// library shapes and is supplied by the caller.
pub(super) fn create_body(
    data: &LoaderData,
    main_class_name_decl: Tokens,
    include_apply_guard: bool,
) -> Tokens {
    let mut body: Vec<Tokens> = Vec::new();
    if include_apply_guard {
        body.push(IfStatementItem::tokens(
            &quote!(params.length > 0 && !(params[0] is String)),
            &ReturnItem::tokens(Some(&quote!(super.create.apply(this, params)))),
            None,
        ));
    }
    body.push(main_class_name_decl);
    body.extend([
        VariableItem::tokens(
            "",
            false,
            "mainClass",
            Some("Class"),
            Some(&quote!(Class(getDefinitionByName(mainClassName)))),
        ),
        IfStatementItem::tokens(
            &quote!(!mainClass),
            &ReturnItem::tokens(Some(&quote!(null))),
            None,
        ),
        VariableItem::tokens(
            "",
            false,
            "instance",
            Some("Object"),
            Some(&quote!(new mainClass())),
        ),
        IfStatementItem::tokens(
            &quote!(instance is IFlexModule),
            &quote!((IFlexModule(instance)).moduleFactory = this;),
            None,
        ),
    ]);
    if !data.fonts.is_empty() {
        // `codegenRegisterEmbeddedFonts` (PreLink.java:1970-1986).
        let registry = quoted("mx.core::IEmbeddedFontRegistry");
        let registry_class = quoted("mx.core::EmbeddedFontRegistry");
        let fonts_key = quoted("fonts");
        body.push(IfItem::tokens(
            &quote!(params.length == 0),
            &seq(&[
                quote!(Singleton.registerClass($registry, Class(getDefinitionByName($registry_class)));),
                quote!(EmbeddedFontRegistry.registerFonts(info()[$fonts_key], this);),
            ]),
            None,
        ));
    }
    body.push(ReturnItem::tokens(Some(&quote!(instance))));
    seq(&body)
}

/// The SystemManager / FlexModuleFactory subclass (mirrors
/// `PreLink.codegenModuleFactory` with `isLibraryCompile=false`).
/// Reference-faithful. The bare inherited references
/// (`addEventListener`, the `allowDomainsInNewRSLs` /
/// `allowInsecureDomainsInNewRSLs` getters, and the `ISWFContext`
/// import/implements) resolve against provisioned framework
/// symbols: the SWC catalog in production, minimal stubs in the
/// hermetic generated-unit tests (`tests/generated_units.rs`). The
/// `frames` map only carries `-frames.frame` entries (root-frame
/// labels are linker layout, owned by `flex-linker`).
#[must_use]
pub fn emit_loader(data: &LoaderData) -> String {
    if data.kind == LoaderKind::SpriteFactory {
        return factory::emit_sprite_factory(data);
    }
    let base = data.kind.base();
    let mut members = Tokens::new();
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        // `codegenLinkInCrossDomainRSLItem`: force the link.
        line(
            &mut members,
            CommentItem::tokens(
                "Cause the CrossDomainRSLItem class to be linked into this application.",
            ),
        );
        line(
            &mut members,
            seq(&[
                ImportDirectiveItem::tokens("mx.core.CrossDomainRSLItem"),
                ExpressionStatementItem::tokens(&quote!(CrossDomainRSLItem)),
            ]),
        );
    }
    // Constructor (`codegenCompatibilityCall`, PreLink.java:1810-1825).
    let mut ctor_body: Vec<Tokens> = Vec::new();
    if let Some(stmt) = compatibility_statement(data) {
        ctor_body.push(stmt);
    }
    ctor_body.push(ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[])));
    line(
        &mut members,
        FunctionItem::tokens("public", &data.class_name, &[], None, &seq(&ctor_body)),
    );
    blank_line(
        &mut members,
        FunctionItem::tokens(
            "override public",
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
            &call_in_context_body(),
        ),
    );
    let main_name = quoted(&data.main_class);
    blank_line(
        &mut members,
        FunctionItem::tokens(
            "override public",
            "create",
            &[Parameter {
                name: "... params",
                ty: None,
                default: None,
            }],
            Some("Object"),
            &create_body(
                data,
                VariableItem::tokens(
                    "",
                    false,
                    "mainClassName",
                    Some("String"),
                    Some(&quote!(params.length == 0 ? $main_name : String(params[0]))),
                ),
                true,
            ),
        ),
    );
    // `codegenEmbeddedApplicaitonAttributes` (PreLink.java:1906,
    // :2153-2160): the splash `@Embed` carrier var (plus its join
    // line separator) sits between `create()` and `info()`.
    if let Some(var) = &data.splash_screen_image_embed_var {
        blank_line(&mut members, raw(var));
    }
    blank_line(&mut members, info::loader_info(data));
    blank_line(&mut members, security::security_wrappers());
    let class = ClassItem::tokens(
        "public",
        &data.class_name,
        Some(&base),
        &["IFlexModuleFactory", "ISWFContext"],
        &members,
    );
    let body = MetadataItem::tokens("ExcludeClass", &[], &class);
    let imports = factory::loader_imports(data, &base);
    render(&PackageItem::tokens_with_directives("", &imports, &body))
}

/// The fonts-present library root source of
/// `CompcPreLink.codegenRootClass` (`CompcPreLink.java:367-393`):
/// `PreLink.codegenModuleFactory("flash.display.Sprite", root,
/// null, …, fonts, …, configuration, null, swcContext, true)`
/// (`CompcPreLink.java:376-393`, `PreLink.java:1834-1933`).
///
/// `fonts` is a `(family, bold, italic)` list — the port's
/// `DefineTag` list (`PreLink.java:1572-1627`). `preloader_import`
/// is the class Java's `getPreloaderClass` selects when root
/// attributes are null (`PreLink.java:2110-2129`); the other null
/// arguments of that call stay empty by the Java rule rather than
/// by a stub.
#[must_use]
pub fn emit_library_root_factory(
    root_class: &str,
    fonts: &[(String, bool, bool)],
    preloader_import: Option<&str>,
    compatibility_version: Option<&str>,
    qualified_type_selectors: bool,
) -> String {
    emit_loader(&LoaderData {
        class_name: root_class.to_string(),
        kind: LoaderKind::SpriteFactory,
        main_class: String::new(),
        mixins: Vec::new(),
        locales: Vec::new(),
        resource_bundles: Vec::new(),
        fonts: fonts
            .iter()
            .map(|(family, bold, italic)| flex_mxml::r#gen::FontFaceInfo {
                family: family.clone(),
                bold: *bold,
                italic: *italic,
            })
            .collect(),
        frames: Vec::new(),
        preloader: None,
        preloader_import: preloader_import.map(str::to_string),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors,
        is_library: true,
        compatibility_version: compatibility_version.map(str::to_string),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: super::LoaderDefaults::default(),
    })
}
