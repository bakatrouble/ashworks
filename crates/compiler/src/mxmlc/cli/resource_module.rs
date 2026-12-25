//! Targetless resource-module compiles (`CommandLineConfiguration
//! .compilingResourceModule`): no file-specs plus
//! `-include-resource-bundles` generates a module source under the
//! Java temp layout; unresolvable bundles error at resolution time.

use std::path::PathBuf;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use super::driver_typed::{DiagnosticCollector, collect_block};

/// Targetless resource-module gate (see module docs): `None` when not
/// a resource-module compile, else the generated source path or the
/// resolution error (already printed to `stderr`).
pub(crate) fn resource_module_target(
    file_specs_empty: bool,
    include_resource_bundles: &[String],
    source_path: &[String],
    locales: &[String],
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Option<Result<String, std::process::ExitCode>> {
    if !file_specs_empty || include_resource_bundles.is_empty() {
        return None;
    }
    let bundles: Vec<String> = include_resource_bundles
        .iter()
        .flat_map(|v| {
            v.split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(ToString::to_string)
        })
        .collect();
    for bundle in &bundles {
        if !bundle_resolvable(bundle, locales, source_path) {
            let message = if locales.len() == 1 {
                format!(
                    "Unable to resolve resource bundle \"{bundle}\" for locale \"{}\".",
                    locales[0]
                )
            } else {
                format!("Unable to resolve resource bundle \"{bundle}\".")
            };
            let block =
                DiagnosticBlock::pathless_error(message).with_code(ReportedCode::ResourceBundle);
            let _ = write!(stderr, "{}", block.render());
            collect_block(records, &block);
            return Some(Err(std::process::ExitCode::from(1)));
        }
    }
    Some(Ok(generate_resource_module(&bundles, locales)))
}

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
    // Deterministic stem: FNV-1a over the bundle/locale
    // inputs — the pid suffix made the generated class name (and
    // its DebugFile basename) differ on every run. Input-derived
    // identity also keeps concurrent compiles collision-free.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in bundles.iter().chain(locales.iter()) {
        for byte in part.bytes().chain(std::iter::once(0)) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    let stem = format!("GeneratedResourceModule{hash:016x}");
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
