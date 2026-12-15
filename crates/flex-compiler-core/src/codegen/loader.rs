//! The SystemManager / FlexModuleFactory loader subclass (`codegenModuleFactory` port).

use super::FrameInfo;
use std::fmt::Write as _;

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
#[allow(
    clippy::too_many_lines,
    reason = "flat codegenModuleFactory template walk (single emission sequence)"
)]
pub fn emit_loader(data: &LoaderData) -> String {
    if data.kind == LoaderKind::SpriteFactory {
        return factory::emit_sprite_factory(data);
    }
    let base = data.kind.base();
    let mut out = String::new();
    out.push_str("package\n{\n\n");
    if data.is_library && !data.fonts.is_empty() {
        out.push_str("import flash.events.Event\n");
    }
    out.push_str("import flash.display.LoaderInfo;\n");
    out.push_str("import flash.text.Font;\n");
    out.push_str("import flash.text.TextFormat;\n");
    out.push_str("import flash.text.engine.TextBlock;\n");
    out.push_str("import flash.text.engine.TextLine;\n");
    out.push_str("import flash.system.ApplicationDomain;\n");
    out.push_str("import flash.system.Security\n");
    out.push_str("import flash.utils.Dictionary;\n");
    out.push_str("import flash.utils.getDefinitionByName;\n");
    out.push_str("import flashx.textLayout.compose.ISWFContext;\n");
    out.push_str("import mx.core.IFlexModule;\n");
    out.push_str("import mx.core.IFlexModuleFactory;\n");
    if !data.fonts.is_empty() {
        out.push_str("import mx.core.EmbeddedFontRegistry;\n");
        out.push_str("import mx.core.Singleton;\n");
    }
    out.push_str("import mx.core.RSLData;\n");
    out.push_str("import mx.events.RSLEvent;\n");
    // Java emits the FlexVersion import when a compatibility version
    // string is set, even at the current version where the ctor
    // assignment is empty (PreLink.java:2060-2063,1810-1825).
    if data.compatibility_version.is_some() {
        out.push_str("import mx.core.FlexVersion;\n");
    }
    if !data.qualified_type_selectors {
        out.push_str("import mx.styles.StyleManager;\n");
        out.push_str("import mx.core.mx_internal;\n");
    }
    let _ = writeln!(out, "import {base};");
    if let Some(dpi) = &data.runtime_dpi_provider_import {
        let _ = writeln!(out, "import {dpi};");
    }
    if let Some(preloader) = &data.preloader_import {
        let _ = writeln!(out, "import {preloader};");
    }
    // `splashScreenImage` class import (PreLink.java:2088-2094):
    // suppressed when the attribute was `@Embed`-valued.
    if data.splash_screen_image_embed_name.is_none()
        && let Some(splash) = &data.splash_screen_image
    {
        let _ = writeln!(out, "import {splash};");
    }
    out.push_str("\n[ExcludeClass]\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    let _ = writeln!(out, "    extends {base}");
    out.push_str("    implements IFlexModuleFactory, ISWFContext\n");
    out.push_str("{\n");
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        // `codegenLinkInCrossDomainRSLItem`: force the link.
        out.push_str(
            "    // Cause the CrossDomainRSLItem class to be linked into this application.\n",
        );
        out.push_str("    import mx.core.CrossDomainRSLItem; CrossDomainRSLItem;\n\n");
    }
    let _ = writeln!(out, "    public function {}()", data.class_name);
    out.push_str("    {\n");
    // `codegenCompatibilityCall` (PreLink.java:1810-1825): empty for an
    // unset or current compatibility version.
    if let Some(version) = super::compatibility_assignment(data.compatibility_version.as_deref()) {
        let _ = writeln!(
            out,
            "        FlexVersion.compatibilityVersionString = \"{version}\";"
        );
    }
    out.push_str("        super();\n");
    out.push_str("    }\n\n");
    out.push_str(
        "    override     public function callInContext(fn:Function, thisArg:Object, argArray:Array, returns:Boolean=true):*\n",
    );
    out.push_str("    {\n");
    out.push_str("        if (returns)\n");
    out.push_str("           return fn.apply(thisArg, argArray);\n");
    out.push_str("        else\n");
    out.push_str("           fn.apply(thisArg, argArray);\n");
    out.push_str("    }\n\n");
    out.push_str("    override     public function create(... params):Object\n");
    out.push_str("    {\n");
    out.push_str("        if (params.length > 0 && !(params[0] is String))\n");
    out.push_str("            return super.create.apply(this, params);\n\n");
    let _ = writeln!(
        out,
        "        var mainClassName:String = params.length == 0 ? \"{}\" : String(params[0]);",
        data.main_class
    );
    out.push_str("        var mainClass:Class = Class(getDefinitionByName(mainClassName));\n");
    out.push_str("        if (!mainClass)\n");
    out.push_str("            return null;\n\n");
    out.push_str("        var instance:Object = new mainClass();\n");
    out.push_str("        if (instance is IFlexModule)\n");
    out.push_str("            (IFlexModule(instance)).moduleFactory = this;\n");
    if !data.fonts.is_empty() {
        // `codegenRegisterEmbeddedFonts` (the unindented closing brace
        // is the template's literal shape).
        out.push_str("        if (params.length == 0) {\n");
        out.push_str("            Singleton.registerClass(\"mx.core::IEmbeddedFontRegistry\",\n");
        out.push_str(
            "                Class(getDefinitionByName(\"mx.core::EmbeddedFontRegistry\")));\n",
        );
        out.push_str("            EmbeddedFontRegistry.registerFonts(info()[\"fonts\"], this);\n");
        out.push('}');
    }
    out.push_str("        return instance;\n");
    out.push_str("    }\n\n");
    // `codegenEmbeddedApplicaitonAttributes` (PreLink.java:1906,
    // :2153-2160): the splash `@Embed` carrier var (plus its join
    // line separator) sits between `create()` and `info()`.
    if let Some(var) = &data.splash_screen_image_embed_var {
        out.push_str(var);
        out.push('\n');
    }
    info::emit_loader_info(data, &mut out);
    out.push_str(&factory::security_wrappers());
    out.push_str("\n}\n\n}\n");
    out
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
