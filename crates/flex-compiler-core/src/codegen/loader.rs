//! The SystemManager / FlexModuleFactory loader subclass (`codegenModuleFactory` port).

use super::FrameInfo;
use super::quoted_list;
use std::fmt::Write as _;

/// Which loader base the factory emitter targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaderKind {
    /// Application roots: `extends mx.managers.SystemManager`.
    SystemManager,
    /// Module / CSS roots: `extends mx.core.FlexModuleFactory`.
    ModuleFactory,
    /// Library (SWC) roots with fonts: `extends flash.display.Sprite`
    /// with its own create/callInContext stubs
    /// (`CompcPreLink.codegenRootClass` shape).
    SpriteFactory,
}

impl LoaderKind {
    fn base(self) -> &'static str {
        match self {
            LoaderKind::SystemManager => "mx.managers.SystemManager",
            LoaderKind::ModuleFactory => "mx.core.FlexModuleFactory",
            LoaderKind::SpriteFactory => "flash.display.Sprite",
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
        return emit_sprite_factory(data);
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
    // Java emits the FlexVersion import only when a compatibility
    // version string is set (the ctor assignment below).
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
    if let Some(version) = &data.compatibility_version {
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
    emit_loader_info(data, &mut out);
    out.push_str(&security_wrappers());
    out.push_str("\n}\n\n}\n");
    out
}

/// The `fonts:` entry of `info()` (`codegenFontList`): families
/// sorted by name, each with its regular/bold/italic/boldItalic flags
/// unioned over its faces.
fn emit_loader_fonts(data: &LoaderData, out: &mut String) {
    use std::collections::BTreeMap;
    let mut grouped: BTreeMap<String, (bool, bool, bool, bool)> = BTreeMap::new();
    for font in &data.fonts {
        let e = grouped.entry(font.family.clone()).or_default();
        e.0 |= !font.bold && !font.italic;
        e.1 |= font.bold;
        e.2 |= font.italic;
        e.3 |= font.bold && font.italic;
    }
    let flag = |b: bool| if b { "true" } else { "false" };
    out.push_str("            fonts:       {\n");
    let n = grouped.len();
    for (i, (name, (plain, bold, italic, bolditalic))) in grouped.iter().enumerate() {
        let _ = writeln!(
            out,
            "\"{name}\" : {{regular:{}, bold:{}, italic:{}, boldItalic:{}}}",
            flag(*plain),
            flag(*bold),
            flag(*italic),
            flag(*bolditalic),
        );
        if i + 1 < n {
            out.push_str(",\n");
        }
    }
    out.push_str("}\n,\n");
}

/// One `cdRsls`/`placeholderRsls` list (`codegenCdRslList`): outer
/// `[\n`, one `[new RSLData(…), …]` group per SWC, `]\n`. Digest
/// verification defaults on. The application-domain argument is the
/// per-RSL configured domain (`PreLink.codegenRslInfoObject`,
/// `PreLink.java:1503` → `getApplicationDomain(swcPath)`,
/// `RuntimeSharedLibrarySettingsConfiguration.java:189-206`), which is
/// `"default"` when the SWC has no override.
fn emit_rsl_list(groups: &[Vec<super::LoaderRsl>], out: &mut String) {
    out.push_str("[\n");
    for (gi, group) in groups.iter().enumerate() {
        out.push('[');
        for (i, rsl) in group.iter().enumerate() {
            if i > 0 {
                out.push_str(",\n");
            }
            let _ = write!(
                out,
                "new RSLData(\"{}\",\n\"{}\",\n\"{}\",\n\"SHA-256\",{},true,\"{}\")",
                rsl.url, rsl.policy_file_url, rsl.digest, rsl.signed, rsl.application_domain
            );
        }
        out.push(']');
        if gi + 1 < groups.len() {
            out.push_str(",\n");
        }
    }
    out.push_str("]\n");
}

/// `applicationDPI`/`backgroundColor` info entries (alphabetical head,
/// before `cdRsls`).
fn emit_defaults_prefix(data: &LoaderData, out: &mut String) {
    if let Some(dpi) = &data.defaults.application_dpi {
        let _ = writeln!(out, "            applicationDPI: \"{dpi}\",");
    }
    if let Some(bg) = &data.defaults.background_color {
        let _ = writeln!(out, "            backgroundColor: \"{bg}\",");
    }
}

/// `frameRate`/`height` info entries (before `mainClassName`).
fn emit_defaults_mid(data: &LoaderData, out: &mut String) {
    if let Some(rate) = &data.defaults.frame_rate {
        let _ = writeln!(out, "            frameRate: \"{rate}\",");
    }
    if let Some(height) = &data.defaults.height {
        let _ = writeln!(out, "            height: \"{height}\",");
    }
}

/// `maxHeight`/`maxWidth`/`minHeight`/`minWidth` info entries
/// (after `mainClassName`, before `mixins`).
fn emit_defaults_post_main(data: &LoaderData, out: &mut String) {
    for (key, value) in [
        ("maxHeight", &data.defaults.max_height),
        ("maxWidth", &data.defaults.max_width),
        ("minHeight", &data.defaults.min_height),
        ("minWidth", &data.defaults.min_width),
    ] {
        if let Some(value) = value {
            let _ = writeln!(out, "            {key}: \"{value}\",");
        }
    }
}

/// Trailing `info()` entries: `placeholderRsls`, `preloader`, bare
/// `rsls`, `runtimeDPIProvider`, and the `width` application default
/// (alphabetical tail).
fn emit_loader_info_tail(data: &LoaderData, out: &mut String) {
    let dpi = data.runtime_dpi_provider_import.as_deref();
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        out.push_str("            placeholderRsls: ");
        emit_rsl_list(&data.placeholder_rsls, out);
        if data.preloader.is_some()
            || !data.rsls.is_empty()
            || dpi.is_some()
            || data.defaults.width.is_some()
        {
            out.push_str(",\n");
        }
    }
    if let Some(preloader) = &data.preloader {
        let comma = if data.rsls.is_empty() && dpi.is_none() && data.defaults.width.is_none() {
            ""
        } else {
            ","
        };
        let _ = writeln!(out, "            preloader: {preloader}{comma}");
    }
    if !data.rsls.is_empty() {
        let entries = data
            .rsls
            .iter()
            .map(|url| format!("{{url: \"{url}\", size: -1}}"))
            .collect::<Vec<_>>()
            .join(", ");
        if dpi.is_some() || data.defaults.width.is_some() {
            let _ = writeln!(out, "            rsls: [{entries}]\n,");
        } else {
            let _ = writeln!(out, "            rsls: [{entries}]\n");
        }
    }
    if let Some(dpi) = dpi {
        let comma = if data.defaults.width.is_some() {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "            runtimeDPIProvider: {dpi}{comma}");
    }
    if let Some(width) = &data.defaults.width {
        let _ = writeln!(out, "            width: \"{width}\"");
    }
}

/// The `info()` override: compiled locales and bundles, the main class
/// name, mixins, `-frames.frame` entries and the preloader key.
fn emit_loader_info(data: &LoaderData, out: &mut String) {
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private var _info:Object;\n\n");
    out.push_str("    override    public function info():Object\n");
    out.push_str("    {\n");
    out.push_str("        if (!_info)\n");
    out.push_str("        {\n");
    out.push_str("            _info = {\n");
    emit_defaults_prefix(data, out);
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        out.push_str("            cdRsls: ");
        emit_rsl_list(&data.cd_rsls, out);
        out.push_str(",\n");
    }
    let _ = writeln!(
        out,
        "            compiledLocales: [ {} ],",
        quoted_list(&data.locales)
    );
    if !data.resource_bundles.is_empty() {
        let _ = writeln!(
            out,
            "            compiledResourceBundleNames: [ {} ],",
            quoted_list(&data.resource_bundles)
        );
    }
    out.push_str("            currentDomain: ApplicationDomain.currentDomain,\n");
    if !data.fonts.is_empty() {
        emit_loader_fonts(data, out);
    }
    emit_defaults_mid(data, out);
    let _ = writeln!(out, "            mainClassName: \"{}\",", data.main_class);
    emit_defaults_post_main(data, out);
    if !data.mixins.is_empty() {
        let has_rsl_groups = !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty();
        let comma = if data.frames.is_empty()
            && !has_rsl_groups
            && data.preloader.is_none()
            && data.rsls.is_empty()
            && data.runtime_dpi_provider_import.is_none()
            && data.defaults.width.is_none()
        {
            ""
        } else {
            ","
        };
        let _ = writeln!(
            out,
            "            mixins: [ {} ]{comma}",
            quoted_list(&data.mixins)
        );
    }
    if !data.frames.is_empty() {
        let frames = data
            .frames
            .iter()
            .map(|frame| {
                let first = frame.classes.first().cloned().unwrap_or_default();
                format!("\"{}\":\"{}\"", frame.label, first)
            })
            .collect::<Vec<_>>()
            .join(", ");
        let has_rsl_groups = !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty();
        let comma = if has_rsl_groups
            || data.preloader.is_some()
            || !data.rsls.is_empty()
            || data.runtime_dpi_provider_import.is_some()
            || data.defaults.width.is_some()
        {
            ","
        } else {
            ""
        };
        let _ = writeln!(out, "            frames: {{{frames}}}{comma}");
    }
    emit_loader_info_tail(data, out);
    out.push_str("            }\n");
    out.push_str("        }\n");
    out.push_str("        return _info;\n");
    out.push_str("    }\n\n");
}

/// The `allowDomain` / `preloadedRSLs` security wrappers (mirrors
/// `codegenModuleFactorySecurityWrapper`, application flavor).
fn security_wrappers() -> String {
    let mut out = String::new();
    // The second blank after info() is the template's literal shape.
    out.push_str("\n    /**\n     *  @private\n     */\n");
    out.push_str("    private var _preloadedRSLs:Dictionary; // key: LoaderInfo, value: Vector.<RSLData>\n\n");
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private var _allowDomainParameters:Vector.<Array>;\n\n");
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private var _allowInsecureDomainParameters:Vector.<Array>;\n\n");
    out.push_str("    /**\n     *  @private\n     *  The RSLs loaded by this system manager before the application\n");
    out.push_str(
        "     *  starts. RSLs loaded by the application are not included in this list.\n     */\n",
    );
    out.push_str("    override public function get preloadedRSLs():Dictionary\n");
    out.push_str("    {\n");
    out.push_str("        if (_preloadedRSLs == null)\n");
    out.push_str("           _preloadedRSLs = new Dictionary(true);\n");
    out.push_str("        return _preloadedRSLs;\n");
    out.push_str("    }\n\n");
    for method in ["allowDomain", "allowInsecureDomain"] {
        out.push_str("    /**\n     *  @private\n");
        let _ = writeln!(
            out,
            "     *  Calls Security.{method}() for the SWF associated with this IFlexModuleFactory"
        );
        out.push_str("     *  plus all the SWFs assocatiated with RSLs preLoaded by this IFlexModuleFactory.\n");
        out.push_str("     *\n     */\n");
        let prop = format!("{method}InRSL");
        let _ = writeln!(
            out,
            "    override public function {method}(... domains):void"
        );
        out.push_str("    {\n");
        let _ = writeln!(out, "        Security.{method}.apply(null, domains);\n");
        out.push_str("        for (var loaderInfo:Object in _preloadedRSLs)\n");
        out.push_str("        {\n");
        let _ = writeln!(
            out,
            "            if (loaderInfo.content && (\"{prop}\" in loaderInfo.content))"
        );
        let _ = writeln!(
            out,
            "                loaderInfo.content[\"{prop}\"].apply(null, domains);"
        );
        // The blank after the loop is template-literal only in the
        // allowDomain wrapper (allowInsecureDomain has none).
        out.push_str(if method == "allowDomain" {
            "        }\n\n"
        } else {
            "        }\n"
        });
        let cap = if method == "allowDomain" {
            "_allowDomainParameters"
        } else {
            "_allowInsecureDomainParameters"
        };
        let _ = writeln!(out, "        if (!{cap})");
        let _ = writeln!(out, "            {cap} = new Vector.<Array>();");
        let _ = writeln!(out, "        {cap}.push(domains);\n");
        out.push_str("        // Run our handler before the default handlers so the RSL is trusted before the\n");
        out.push_str("        // default handlers run.\n");
        out.push_str("        addEventListener(RSLEvent.RSL_ADD_PRELOADED, addPreloadedRSLHandler, false, 50);\n");
        out.push_str("    }\n\n");
    }
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private function addPreloadedRSLHandler(event:RSLEvent):void\n");
    out.push_str("    {\n");
    out.push_str("        var loaderInfo:LoaderInfo = event.loaderInfo;\n");
    out.push_str("        if (!loaderInfo || !loaderInfo.content)\n");
    out.push_str("            return;\n");
    out.push_str("        var domains:Array\n");
    out.push_str("        if (allowDomainsInNewRSLs && _allowDomainParameters)\n");
    out.push_str("        {\n");
    out.push_str("            for each (domains in _allowDomainParameters)\n");
    out.push_str("            {\n");
    out.push_str("                if (\"allowDomainInRSL\" in loaderInfo.content)\n");
    out.push_str(
        "                    loaderInfo.content[\"allowDomainInRSL\"].apply(null, domains);\n",
    );
    out.push_str("            }\n");
    out.push_str("        }\n\n");
    out.push_str("        if (allowInsecureDomainsInNewRSLs && _allowInsecureDomainParameters)\n");
    out.push_str("        {\n");
    out.push_str("            for each (domains in _allowInsecureDomainParameters)\n");
    out.push_str("            {\n");
    out.push_str("                if (\"allowInsecureDomainInRSL\" in loaderInfo.content)\n");
    out.push_str("                    loaderInfo.content[\"allowInsecureDomainInRSL\"].apply(null, domains);\n");
    out.push_str("            }\n");
    out.push_str("        }\n");
    out.push_str("    }\n\n");
    out
}

/// The library Sprite-root factory (`CompcPreLink.codegenRootClass`
/// with fonts): extends `flash.display.Sprite`, implements the
/// factory interfaces with stub bodies, registers fonts on
/// `Event.COMPLETE`. Shape pinned byte-for-byte from the retained
/// reference library unit (libfont probe); `info()` carries only
/// `currentDomain` + `fonts` in this shape.
#[allow(
    clippy::too_many_lines,
    reason = "flat Sprite factory template walk mirroring the retained ref unit"
)]
fn emit_sprite_factory(data: &LoaderData) -> String {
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
    if data.compatibility_version.is_some() {
        out.push_str("import mx.core.FlexVersion;\n");
    }
    out.push_str("import flash.display.Sprite;\n");
    if let Some(preloader) = &data.preloader_import {
        let _ = writeln!(out, "import {preloader};");
    }
    out.push_str("\n[ExcludeClass]\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    out.push_str("    extends flash.display.Sprite\n");
    out.push_str("    implements IFlexModuleFactory, ISWFContext\n");
    out.push_str("{\n");
    let _ = writeln!(out, "    public function {}()", data.class_name);
    out.push_str("    {\n");
    if let Some(version) = &data.compatibility_version {
        let _ = writeln!(
            out,
            "        FlexVersion.compatibilityVersionString = \"{version}\";"
        );
    }
    out.push_str("        super();\n");
    out.push_str(
        "        this.root.loaderInfo.addEventListener(Event.COMPLETE, RSLRootCompleteListener);\n",
    );
    out.push_str("    }\n\n");
    out.push_str("    public function callInContext(fn:Function, thisArg:Object, argArray:Array, returns:Boolean=true):*\n");
    out.push_str("    {\n");
    out.push_str("        if (returns)\n");
    out.push_str("           return fn.apply(thisArg, argArray);\n");
    out.push_str("        else\n");
    out.push_str("           fn.apply(thisArg, argArray);\n");
    out.push_str("    }\n\n");
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str(
        "    public function addPreloadedRSL(loaderInfo:LoaderInfo, rsl:Vector.<RSLData>):void\n",
    );
    out.push_str("    {\n    }\n\n");
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str("    public function getImplementation(interfaceName:String):Object\n");
    out.push_str("    {\n        return null;\n    }\n\n");
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str("    public function registerImplementation(interfaceName:String,\n");
    out.push_str("                                           impl:Object):void\n");
    out.push_str("    {\n    }\n\n");
    out.push_str("    public function create(... params):Object\n");
    out.push_str("    {\n");
    out.push_str("        var mainClassName:String = String(params[0])\n");
    out.push_str("        var mainClass:Class = Class(getDefinitionByName(mainClassName));\n");
    out.push_str("        if (!mainClass)\n");
    out.push_str("            return null;\n\n");
    out.push_str("        var instance:Object = new mainClass();\n");
    out.push_str("        if (instance is IFlexModule)\n");
    out.push_str("            (IFlexModule(instance)).moduleFactory = this;\n");
    if !data.fonts.is_empty() {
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
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private var _info:Object;\n\n");
    out.push_str("    public function info():Object\n");
    out.push_str("    {\n");
    out.push_str("        if (!_info)\n");
    out.push_str("        {\n");
    out.push_str("            _info = {\n");
    out.push_str("            currentDomain: ApplicationDomain.currentDomain");
    if !data.fonts.is_empty() {
        out.push_str(",\n");
        // The library shape's fonts entry is last (no trailing comma).
        let mut fonts_block = String::new();
        emit_loader_fonts(data, &mut fonts_block);
        out.push_str(fonts_block.strip_suffix(",\n").unwrap_or(&fonts_block));
    }
    out.push_str("\n            }\n");
    out.push_str("        }\n");
    out.push_str("        return _info;\n");
    out.push_str("    }\n\n");
    out.push_str("   /*\n");
    out.push_str("    *  Calls Security.allowDomain() for the SWF associated with this RSL\n");
    out.push_str("    *  @param a list of domains to trust. This parameter is passed to Security.allowDomain().\n");
    out.push_str("    */\n");
    out.push_str("   public function allowDomainInRSL(... domains):void\n");
    out.push_str("   {\n");
    out.push_str("       Security.allowDomain.apply(null, domains);\n");
    out.push_str("   }\n\n");
    out.push_str("   /*\n");
    out.push_str(
        "    *  Calls Security.allowInsecureDomain() for the SWF associated with this RSL\n",
    );
    out.push_str("    *  @param a list of domains to trust. This parameter is passed to Security.allowInsecureDomain().\n");
    out.push_str("    */\n");
    out.push_str("   public function allowInsecureDomainInRSL(... domains):void\n");
    out.push_str("   {\n");
    out.push_str("       Security.allowInsecureDomain.apply(null, domains);\n");
    out.push_str("   }\n\n");
    for prop in ["allowDomainsInNewRSLs", "allowInsecureDomainsInNewRSLs"] {
        out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
        let _ = writeln!(out, "    public function get {prop}():Boolean");
        out.push_str("    {\n        return false;\n    }\n\n");
        out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
        let _ = writeln!(out, "    public function set {prop}(value:Boolean):void");
        out.push_str("    {\n    }\n\n");
    }
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str("    public function get preloadedRSLs():Dictionary\n");
    out.push_str("    {\n        return null;\n    }\n\n");
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str("    public function allowDomain(... domains):void\n");
    out.push_str("    {\n    }\n\n");
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     *\n     */\n");
    out.push_str("    public function allowInsecureDomain(... domains):void\n");
    out.push_str("    {\n    }\n\n\n");
    out.push_str("    private function RSLRootCompleteListener(event:Event):void\n");
    out.push_str("    {\n");
    out.push_str("        EmbeddedFontRegistry.registerFonts(info()[\"fonts\"], this)\n");
    out.push_str(
        "        this.root.removeEventListener(Event.COMPLETE, RSLRootCompleteListener);\n",
    );
    out.push_str("    }\n");
    out.push_str("}\n\n}\n");
    out
}
