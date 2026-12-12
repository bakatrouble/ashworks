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
}

impl LoaderKind {
    fn base(self) -> &'static str {
        match self {
            LoaderKind::SystemManager => "mx.managers.SystemManager",
            LoaderKind::ModuleFactory => "mx.core.FlexModuleFactory",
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
    pub frames: Vec<FrameInfo>,
    /// `preloader` info value (`None` omits the key — the CSS-factory
    /// shape observed in the blessed corpus).
    pub preloader: Option<String>,
    pub compatibility_version: Option<String>,
}

/// The SystemManager / FlexModuleFactory subclass (mirrors
/// `PreLink.codegenModuleFactory` with `isLibraryCompile=false`).
/// Reference-faithful apart from three analyzer-silent deviations: bare
/// `addEventListener` calls are `this.`-qualified (a baseless-class bare
/// call would otherwise read as a possibly-undefined method), the
/// inherited `allowDomainsInNewRSLs` / `allowInsecureDomainsInNewRSLs`
/// getters are `this.`-qualified (the hermetic generated-unit tests run
/// with an empty symbol table, so the base-class members from
/// `FlexModuleFactory`/`SystemManager` cannot resolve — same implicit
/// receiver the reference uses), and no `ISWFContext` import/implements
/// (the interface cannot resolve hermetically; `callInContext` is still
/// emitted). The `frames` map only carries `-frames.frame` entries
/// (root-frame labels are linker layout, owned by `flex-linker`).
#[must_use]
pub fn emit_loader(data: &LoaderData) -> String {
    let base = data.kind.base();
    let mut out = String::new();
    out.push_str("package\n{\n\n");
    out.push_str("import flash.display.LoaderInfo;\n");
    out.push_str("import flash.text.Font;\n");
    out.push_str("import flash.text.TextFormat;\n");
    out.push_str("import flash.text.engine.TextBlock;\n");
    out.push_str("import flash.text.engine.TextLine;\n");
    out.push_str("import flash.system.ApplicationDomain;\n");
    out.push_str("import flash.system.Security\n");
    out.push_str("import flash.utils.Dictionary;\n");
    out.push_str("import flash.utils.getDefinitionByName;\n");
    out.push_str("import mx.core.IFlexModule;\n");
    out.push_str("import mx.core.IFlexModuleFactory;\n");
    out.push_str("import mx.core.RSLData;\n");
    out.push_str("import mx.events.RSLEvent;\n");
    out.push_str("import mx.core.FlexVersion;\n");
    let _ = writeln!(out, "import {base};");
    if let Some(preloader) = &data.preloader {
        let _ = writeln!(out, "import {preloader};");
    }
    out.push_str("\n[ExcludeClass]\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    let _ = writeln!(out, "    extends {base}");
    out.push_str("    implements IFlexModuleFactory\n");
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
    out.push_str("        return instance;\n");
    out.push_str("    }\n\n");
    emit_loader_info(data, &mut out);
    out.push_str(&security_wrappers());
    out.push_str("}\n\n}\n");
    out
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
    let _ = writeln!(out, "            mainClassName: \"{}\",", data.main_class);
    if !data.mixins.is_empty() {
        let _ = writeln!(
            out,
            "            mixins: [ {} ],",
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
        let _ = writeln!(out, "            frames: {{{frames}}},");
    }
    if let Some(preloader) = &data.preloader {
        let _ = writeln!(out, "            preloader: {preloader}");
    }
    out.push_str("            }\n");
    out.push_str("        }\n");
    out.push_str("        return _info;\n");
    out.push_str("    }\n\n");
}

/// The `allowDomain` / `preloadedRSLs` security wrappers (mirrors
/// `codegenModuleFactorySecurityWrapper`, application flavor).
fn security_wrappers() -> String {
    let mut out = String::new();
    out.push_str("    /**\n     *  @private\n     */\n");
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
        out.push_str("        }\n\n");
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
        out.push_str("        this.addEventListener(RSLEvent.RSL_ADD_PRELOADED, addPreloadedRSLHandler, false, 50);\n");
        out.push_str("    }\n\n");
    }
    out.push_str("    /**\n     *  @private\n     */\n");
    out.push_str("    private function addPreloadedRSLHandler(event:RSLEvent):void\n");
    out.push_str("    {\n");
    out.push_str("        var loaderInfo:LoaderInfo = event.loaderInfo;\n");
    out.push_str("        if (!loaderInfo || !loaderInfo.content)\n");
    out.push_str("            return;\n");
    out.push_str("        var domains:Array\n");
    out.push_str("        if (this.allowDomainsInNewRSLs && _allowDomainParameters)\n");
    out.push_str("        {\n");
    out.push_str("            for each (domains in _allowDomainParameters)\n");
    out.push_str("            {\n");
    out.push_str("                if (\"allowDomainInRSL\" in loaderInfo.content)\n");
    out.push_str(
        "                    loaderInfo.content[\"allowDomainInRSL\"].apply(null, domains);\n",
    );
    out.push_str("            }\n");
    out.push_str("        }\n\n");
    out.push_str(
        "        if (this.allowInsecureDomainsInNewRSLs && _allowInsecureDomainParameters)\n",
    );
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
