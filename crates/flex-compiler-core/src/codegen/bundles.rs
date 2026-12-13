use std::path::PathBuf;

use super::maybe_keep_generated;
use super::quoted_list;
use super::{BUNDLE_INFO_CLASS, PreLinkConfig};
use std::fmt::Write as _;
/// `_CompiledResourceBundleInfo` (exact port of
/// `I18nUtils.codegenCompiledResourceBundleInfo`).
#[must_use]
pub fn emit_resource_bundle_info(locales: &[String], bundles: &[String]) -> String {
    let mut out = String::new();
    out.push_str("package \n{\n\n");
    out.push_str("[ExcludeClass]\n\n");
    let _ = writeln!(out, "public class {BUNDLE_INFO_CLASS}");
    out.push_str("{\n");
    out.push_str("    public static function get compiledLocales():Array /* of String */\n");
    out.push_str("    {\n");
    let _ = writeln!(out, "        return [ {} ];", quoted_list(locales));
    out.push_str("    }\n\n");
    out.push_str(
        "    public static function get compiledResourceBundleNames():Array /* of String */\n",
    );
    out.push_str("    {\n");
    let _ = writeln!(out, "        return [ {} ];", quoted_list(bundles));
    out.push_str("    }\n");
    out.push_str("}\n\n}\n");
    out
}

/// Inputs to [`emit_resource_module`].
#[derive(Debug, Clone)]
pub struct ResourceModuleData {
    pub class_name: String,
    pub locales: Vec<String>,
    pub bundles: Vec<String>,
}

/// The `GeneratedResourceModule` class for `-include-resource-bundles`
/// (structural port of `I18nUtils.codegenResourceModule`: a `ModuleBase`
/// implementing `IResourceModule` that instantiates each compiled bundle
/// class by name). The Java name carries a temp-file counter
/// (`GeneratedResourceModule123`); ours is deterministic.
#[must_use]
pub fn emit_resource_module(data: &ResourceModuleData) -> String {
    let mut out = String::new();
    out.push_str("package\n{\n\n");
    out.push_str("import flash.utils.getDefinitionByName;\n");
    out.push_str("import mx.modules.ModuleBase;\n");
    out.push_str("import mx.resources.IResourceModule;\n");
    out.push_str("import mx.resources.ResourceBundle;\n\n");
    for bundle in &data.bundles {
        let _ = writeln!(out, "[ResourceBundle(\"{bundle}\")]");
    }
    let _ = write!(out, "\npublic class {} extends ModuleBase", data.class_name);
    out.push_str("    implements IResourceModule\n");
    out.push_str("{\n");
    out.push_str("    private static var resourceBundleClassNames:Array =\n");
    out.push_str("    [\n");
    for bundle in &data.bundles {
        for locale in &data.locales {
            let _ = writeln!(out, "        \"{locale}${bundle}_properties\",");
        }
    }
    out.push_str("    ];\n\n");
    let _ = writeln!(out, "    public function {}()", data.class_name);
    out.push_str("    {\n");
    out.push_str("        super();\n");
    out.push_str("    }\n\n");
    out.push_str("    private var _resourceBundles:Array;\n\n");
    out.push_str("    public function get resourceBundles():Array\n");
    out.push_str("    {\n");
    out.push_str("        if (!_resourceBundles)\n");
    out.push_str("        {\n");
    out.push_str("            _resourceBundles = [];\n");
    out.push_str("            var n:int = resourceBundleClassNames.length;\n");
    out.push_str("            for (var i:int = 0; i < n; i++)\n");
    out.push_str("            {\n");
    out.push_str("                var resourceBundleClass:Class =\n");
    out.push_str("                    Class(getDefinitionByName(resourceBundleClassNames[i]));\n");
    out.push_str(
        "                var resourceBundle:ResourceBundle = new resourceBundleClass();\n",
    );
    out.push_str("                _resourceBundles.push(resourceBundle);\n");
    out.push_str("            }\n");
    out.push_str("        }\n\n");
    out.push_str("        return _resourceBundles;\n");
    out.push_str("    }\n");
    out.push_str("}\n\n}\n");
    out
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
