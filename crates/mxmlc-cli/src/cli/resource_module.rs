//! Targetless resource-module compiles (`CommandLineConfiguration
//! .compilingResourceModule`): no file-specs plus
//! `-include-resource-bundles` generates a module source under the
//! Java temp layout; unresolvable bundles error at resolution time.

use std::path::PathBuf;

/// Whether `{bundle}.properties` exists under the cwd, a source-path
/// entry, or a `locale/{locale}` / `{locale}` subdirectory of either.
#[must_use]
pub(crate) fn bundle_resolvable(bundle: &str, locales: &[String], source_paths: &[String]) -> bool {
    let mut dirs: Vec<PathBuf> = vec![PathBuf::from(".")];
    for entry in source_paths {
        if entry.contains('$') {
            continue;
        }
        if entry.contains("{locale}") {
            for locale in locales {
                dirs.push(PathBuf::from(entry.replace("{locale}", locale)));
            }
        } else {
            dirs.push(PathBuf::from(entry));
        }
    }
    let file = format!("{bundle}.properties");
    for dir in &dirs {
        if dir.join(&file).is_file() {
            return true;
        }
        for locale in locales {
            if dir.join("locale").join(locale).join(&file).is_file()
                || dir.join(locale).join(&file).is_file()
            {
                return true;
            }
        }
    }
    false
}

/// Write the generated resource-module source (`I18nUtils
/// .codegenResourceModule`) under
/// `$TMP/Adobe/Flex/GeneratedResourceModules/` and return its path.
#[must_use]
pub(crate) fn generate_resource_module(bundles: &[String], locales: &[String]) -> String {
    let dir = std::env::temp_dir()
        .join("Adobe")
        .join("Flex")
        .join("GeneratedResourceModules");
    let _ = std::fs::create_dir_all(&dir);
    let stem = format!("GeneratedResourceModule{}", std::process::id());
    let path = dir.join(format!("{stem}.as"));
    let mut metadata = String::new();
    for bundle in bundles {
        use std::fmt::Write as _;
        let _ = writeln!(metadata, "[ResourceBundle(\"{bundle}\")]");
    }
    let mut class_names: Vec<String> = Vec::new();
    for locale in locales {
        for bundle in bundles {
            class_names.push(format!("{locale}${bundle}_properties"));
        }
    }
    let joined = class_names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(",\n        ");
    let code = format!(
        "package \n{{\n\nimport flash.utils.getDefinitionByName\nimport mx.modules.ModuleBase;\nimport mx.resources.IResourceModule;\nimport mx.resources.ResourceBundle;\n\n[ExcludeClass]\n\n{metadata}\npublic class {stem} extends ModuleBase\n    implements IResourceModule\n{{\n    private static var resourceBundleClassNames:Array /* of String */ =\n    [\n        {joined}\n    ];\n\n    public function {stem}()\n    {{\n        super();\n    }}\n\n    private var _resourceBundles:Array /* of ResourceBundle */;\n\n    public function get resourceBundles():Array /* of ResourceBundle */\n    {{\n        if (!_resourceBundles)\n        {{\n            _resourceBundles = [];\n            var n:int = resourceBundleClassNames.length;\n            for (var i:int = 0; i < n; i++)\n            {{\n                var resourceBundleClass:Class =\n                    Class(getDefinitionByName(resourceBundleClassNames[i]));\n                var resourceBundle:ResourceBundle = new resourceBundleClass();\n                _resourceBundles.push(resourceBundle);\n            }}\n        }}\n        return _resourceBundles;\n    }}\n}}\n\n}}\n"
    );
    let _ = std::fs::write(&path, code);
    path.to_string_lossy().into_owned()
}
