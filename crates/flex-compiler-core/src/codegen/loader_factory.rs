//! The Sprite-factory loader shape and security wrappers (`CompcPreLink.codegenRootClass` port).

use super::LoaderData;
use super::info::emit_loader_fonts;
use std::fmt::Write as _;

/// The `allowDomain` / `preloadedRSLs` security wrappers (mirrors
/// `codegenModuleFactorySecurityWrapper`, application flavor).
pub(super) fn security_wrappers() -> String {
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
#[allow(
    clippy::too_many_lines,
    reason = "flat codegenModuleFactory template walk (single emission sequence)"
)]
pub(super) fn emit_sprite_factory(data: &LoaderData) -> String {
    let mut out = String::new();
    out.push_str("package\n{\n\n"); // PreLink.java:1859-1860
    // `codegenImports` (PreLink.java:2035-2098).
    // `codegenEventImport` (PreLink.java:2140-2151): only a library
    // compile with fonts emits the leading Event import (no semicolon).
    if data.is_library && !data.fonts.is_empty() {
        out.push_str("import flash.events.Event\n");
    }
    // Fixed imports (PreLink.java:2044-2058).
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
    // `codegenImportEmbeddedFontRegistry` (PreLink.java:1953-1967).
    if !data.fonts.is_empty() {
        out.push_str("import mx.core.EmbeddedFontRegistry;\n");
        out.push_str("import mx.core.Singleton;\n");
    }
    out.push_str("import mx.core.RSLData;\n");
    out.push_str("import mx.events.RSLEvent;\n");
    // `FlexVersion` import when the compatibility string is set, even
    // at the current version (PreLink.java:2060-2063).
    if data.compatibility_version.is_some() {
        out.push_str("import mx.core.FlexVersion;\n");
    }
    // Unqualified type selectors flip the runtime default
    // (PreLink.java:2065-2070).
    if !data.qualified_type_selectors {
        out.push_str("import mx.styles.StyleManager;\n");
        out.push_str("import mx.core.mx_internal;\n");
    }
    // The base argument of the call (CompcPreLink.java:376;
    // PreLink.java:2072).
    out.push_str("import flash.display.Sprite;\n");
    // `runtimeDPIProvider` root attribute (PreLink.java:2074-2079) —
    // CompcPreLink passes null root attributes (CompcPreLink.java:378-384).
    if let Some(dpi) = &data.runtime_dpi_provider_import {
        let _ = writeln!(out, "import {dpi};");
    }
    // `getPreloaderClass` (PreLink.java:2081-2086, 2110-2129).
    if let Some(preloader) = &data.preloader_import {
        let _ = writeln!(out, "import {preloader};");
    }
    // `splashScreenImage` class import (PreLink.java:2088-2094);
    // CompcPreLink passes null root attributes
    // (CompcPreLink.java:378-384), so the field is `None` there.
    // The embed arm suppresses the import exactly as in the main
    // loader path (`:2088-2094` condition).
    if data.splash_screen_image_embed_name.is_none()
        && let Some(splash) = &data.splash_screen_image
    {
        let _ = writeln!(out, "import {splash};");
    }
    out.push('\n'); // PreLink.java:2096
    out.push_str("[ExcludeClass]\n"); // PreLink.java:1863
    // PreLink.java:1864-1867 (base from CompcPreLink.java:376).
    let _ = writeln!(out, "public class {}", data.class_name);
    out.push_str("    extends flash.display.Sprite\n");
    out.push_str("    implements IFlexModuleFactory, ISWFContext\n");
    out.push_str("{\n");
    // `codegenLinkInCrossDomainRSLItem` (PreLink.java:1936-1951) is
    // empty: CompcPreLink passes null cdRsls (CompcPreLink.java:382).
    let _ = writeln!(out, "    public function {}()", data.class_name);
    out.push_str("    {\n");
    // `codegenCompatibilityCall` (PreLink.java:1810-1825): empty for an
    // unset or current compatibility version.
    if let Some(version) =
        crate::codegen::compatibility_assignment(data.compatibility_version.as_deref())
    {
        let _ = writeln!(
            out,
            "        FlexVersion.compatibilityVersionString = \"{version}\";"
        );
    }
    out.push_str("        super();\n"); // PreLink.java:1872
    // `codegenAddRslCompleteListener` (PreLink.java:2293-2305): only a
    // library compile with fonts registers the listener.
    if data.is_library && !data.fonts.is_empty() {
        out.push_str(
            "        this.root.loaderInfo.addEventListener(Event.COMPLETE, RSLRootCompleteListener);\n",
        );
    }
    out.push_str("    }\n\n"); // PreLink.java:1874
    // `callInContext` (PreLink.java:1880-1888): no `override` because
    // isLibraryCompile is true (CompcPreLink.java:393).
    out.push_str("    public function callInContext(fn:Function, thisArg:Object, argArray:Array, returns:Boolean=true):*\n");
    out.push_str("    {\n");
    out.push_str("        if (returns)\n");
    out.push_str("           return fn.apply(thisArg, argArray);\n");
    out.push_str("        else\n");
    out.push_str("           fn.apply(thisArg, argArray);\n");
    out.push_str("    }\n\n");
    // `codegenAddPreloadedRSLStub` (PreLink.java:2600-2619).
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str(
        "    public function addPreloadedRSL(loaderInfo:LoaderInfo, rsl:Vector.<RSLData>):void\n",
    );
    out.push_str("    {\n    }\n\n");
    // `codegenGetRegisterImplementationStubs` (PreLink.java:2561-2589).
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str("    public function getImplementation(interfaceName:String):Object\n");
    out.push_str("    {\n        return null;\n    }\n\n");
    out.push_str("    /**\n     *  @private\n     *  Stub for RSL\n     */\n");
    out.push_str("    public function registerImplementation(interfaceName:String,\n");
    out.push_str("                                           impl:Object):void\n");
    out.push_str("    {\n    }\n\n");
    // `create()` (PreLink.java:1891-1905): no `override`, and
    // `codegenCreateApply` (PreLink.java:1988-2001) is empty for a
    // library compile.
    out.push_str("    public function create(... params):Object\n");
    out.push_str("    {\n");
    // `codegenGetMainClassName` with null topLevelWindowClass
    // (PreLink.java:2003-2015; CompcPreLink.java:378).
    out.push_str("        var mainClassName:String = String(params[0])\n");
    out.push_str("        var mainClass:Class = Class(getDefinitionByName(mainClassName));\n");
    out.push_str("        if (!mainClass)\n");
    out.push_str("            return null;\n\n");
    out.push_str("        var instance:Object = new mainClass();\n");
    out.push_str("        if (instance is IFlexModule)\n");
    out.push_str("            (IFlexModule(instance)).moduleFactory = this;\n");
    // `codegenRegisterEmbeddedFonts` (PreLink.java:1970-1986). The
    // closing brace has no trailing line separator in the Java template.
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
    // `codegenEmbeddedApplicaitonAttributes` (PreLink.java:2153-2160)
    // is empty: rootAttributeEmbedVars is null (CompcPreLink.java:381).
    // `info()` (PreLink.java:1907-1924): no `override` for a library
    // compile. `codegenInfo` (PreLink.java:2162-2283) holds only
    // currentDomain (:2179) and fonts (:2265-2266), in TreeMap order
    // (:2177), via `codegenFontList` (PreLink.java:1572-1627).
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
    // `codegenRSLSecurityWrapper` (PreLink.java:2525-2550).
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
    // `codegenModuleFactorySecurityWrapper` (PreLink.java:2342-2351)
    // delegates to `codegenModuleFactorySecurityWrapperStubs`
    // (PreLink.java:2458-2517) for a library compile with fonts.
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
    // `codegenRslCompleteListener` (PreLink.java:2316-2332): the same
    // library-with-fonts gate as the registration above.
    if data.is_library && !data.fonts.is_empty() {
        out.push_str("    private function RSLRootCompleteListener(event:Event):void\n");
        out.push_str("    {\n");
        out.push_str("        EmbeddedFontRegistry.registerFonts(info()[\"fonts\"], this)\n");
        out.push_str(
            "        this.root.removeEventListener(Event.COMPLETE, RSLRootCompleteListener);\n",
        );
        out.push_str("    }\n");
    }
    out.push_str("}\n\n}\n"); // PreLink.java:1928-1929
    out
}
