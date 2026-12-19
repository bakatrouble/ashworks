//! Generated class/source names and `-keep-generated` file helpers.

use std::path::{Path, PathBuf};

use super::PreLinkConfig;

/// Java `String.replaceAll("[^A-Za-z0-9]", "_")`, as used for generated
/// loader class names.
#[must_use]
pub fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Whether a superclass view marks a loader-aware root: Java
/// `DocumentBuilder.generateLoaderInfo` (`DocumentBuilder.java:
/// 1253-1273`) generates the loader iff
/// `document.getSuperClass().getLoaderClass() != null`, and
/// `TypeTable.getLoaderClass` (`TypeTable.java:654-664`) reads the
/// inherited `[Frame(factoryClass=…)]` metadata
/// (`mx.core.Application`/`spark.components.Application` name
/// `mx.managers.SystemManager`; modules name
/// `mx.core.FlexModuleFactory`). The harvested census row
/// (`ComponentInfo.frame_factory_class`) carries the value; without a
/// type table no loader root is known.
#[must_use]
pub fn is_loader_root(info: Option<&flex_mxml::r#gen::ComponentInfo>) -> bool {
    info.is_some_and(|info| info.frame_factory_class.is_some())
}

/// The `factoryClass` item of the first `[Frame(…)]` metadata entry in
/// ActionScript source text, if any (Java `TypeTable.getLoaderClass`
/// reads the first entry's `factoryClass`). Source-text fallback for
/// classes with no SWC census row (e.g. a same-compilation `.as`
/// definition carrying its own `[Frame]`).
#[must_use]
pub fn scrape_frame_factory_class(text: &str) -> Option<String> {
    let at = text.find("[Frame(")?;
    let tail = &text[at..];
    let end = tail.find(']').unwrap_or(tail.len());
    let body = &tail[..end];
    let needle = "factoryClass=\"";
    let start = body.find(needle)? + needle.len();
    let value = &body[start..];
    let close = value.find('"')?;
    (!value[..close].is_empty()).then(|| value[..close].to_string())
}

/// `_<Class>_FlexInit` (no package prefix — mirrors `DocumentBuilder`).
#[must_use]
pub fn flex_init_class(main_class: &str) -> String {
    sanitize(&format!("_{main_class}_FlexInit"))
}

/// `_<Class>_FlexInit-generated.as`.
#[must_use]
pub fn flex_init_source(main_class: &str) -> String {
    format!("{}-generated.as", flex_init_class(main_class))
}

/// `_<Class>_<sanitized base>` for MXML roots (`_` + class + `_` + base,
/// then sanitized — mirrors `DocumentBuilder.generateLoaderInfo`).
#[must_use]
pub fn loader_class(main_class: &str, base: &str) -> String {
    sanitize(&format!("_{main_class}_{}", base.replace(':', ".")))
}

/// `<Window>_<sanitized base>` for non-MXML roots (no leading underscore —
/// mirrors `PreLink.processLoaderClass`'s AS branch, which the CSS root
/// takes through `loaderClassBase`).
#[must_use]
pub fn factory_class(window_class: &str, base: &str) -> String {
    sanitize(&format!("{window_class}_{}", base.replace(':', ".")))
}

/// Loader source name (link-report form, no `-generated` suffix).
#[must_use]
pub fn loader_source(class: &str) -> String {
    format!("{class}.as")
}

/// `_<Class>_Styles` (mirrors `StylesContainer.processDependencies`).
#[must_use]
pub fn styles_class(main_class: &str) -> String {
    sanitize(&format!("_{main_class}_Styles"))
}

/// `_<Package_>Class WatcherSetupUtil` (mirrors
/// `MxmlDocument.getWatcherSetupUtilClassName`).
#[must_use]
pub fn watcher_setup_class(package: &str, class: &str) -> String {
    if package.is_empty() {
        sanitize(&format!("_{class}WatcherSetupUtil"))
    } else {
        sanitize(&format!(
            "_{}_{class}WatcherSetupUtil",
            package.replace('.', "_")
        ))
    }
}

/// WatcherSetupUtil source name (link-report form).
#[must_use]
pub fn watcher_setup_source(class: &str) -> String {
    format!("{class}.as")
}

/// Record the unit's own watcher-setup dependency when its generated
/// code references the watcher by name. Mirrors the reference:
/// `DataBindingExtension.generateWatcherSetupUtilClasses` generates
/// `_XWatcherSetupUtil` for a bindable host class `X`
/// (`DataBindingExtension.java:966-988`), the generated host code
/// loads it via `getDefinitionByName("_XWatcherSetupUtil")`
/// (`ImplementationGenerator.java:3095-3105`), and
/// `CompilerAPI.addGeneratedSources` adds the watcher `MultiName`
/// to the *host* unit's expressions (`CompilerAPI.java:3497-3532`),
/// which `resolveMultiName` then promotes to a `QName` expression
/// dep (`CompilerAPI.java:3740-3780`). The host is the unit defining
/// `X` — for a generated renderer AS unit, that unit itself, not
/// the enclosing MXML document.
pub fn record_watcher_dependency(unit: &mut crate::CompilationUnit, text: &str) {
    for watcher in watcher_dependency_names(&unit.definitions, text) {
        unit.deps.add_kinded(
            flex_ids::QName::parse_any(&watcher),
            flex_ids::DepKinds::EXPRESSION,
        );
    }
}

/// The watcher-setup class names `record_watcher_dependency`
/// records for `definitions` against `text` (slice-6 record
/// phase: same names, collected without mutating a unit).
#[must_use]
pub fn watcher_dependency_names(definitions: &[String], text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for def in definitions {
        let (package, class) = match def.rsplit_once('.') {
            Some((pkg, cls)) => (pkg, cls),
            None => ("", def.as_str()),
        };
        let watcher = watcher_setup_class(package, class);
        let double_quoted = format!("getDefinitionByName(\"{watcher}\")");
        let single_quoted = format!("getDefinitionByName('{watcher}')");
        if text.contains(&double_quoted) || text.contains(&single_quoted) {
            names.push(watcher);
        }
    }
    names
}

/// `_CompiledResourceBundleInfo` (mirrors `I18nUtils`).
pub const BUNDLE_INFO_CLASS: &str = "_CompiledResourceBundleInfo";
/// `_CompiledResourceBundleInfo-generated.as`.
pub const BUNDLE_INFO_SOURCE: &str = "_CompiledResourceBundleInfo-generated.as";

/// On-disk name under `-keep-generated` (mirrors `PreLink.saveGenerated`):
/// `X.as` → `X-generated.as`; names already carrying `-generated.as` (and
/// the style/watcher sources, which never pass through `saveGenerated`)
/// are unchanged. `renamed` selects the loader/factory/FlexInit/bundle
/// path (`true`) vs the style/watcher path (`false`).
#[must_use]
pub fn keep_name(link_name: &str, renamed: bool) -> String {
    const SUFFIX: &str = "-generated.as";
    if !renamed {
        return link_name.to_string();
    }
    let is_as = Path::new(link_name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("as"));
    if link_name.ends_with(SUFFIX) || !is_as {
        return link_name.to_string();
    }
    let stem = &link_name[..link_name.len() - ".as".len()];
    format!("{stem}{SUFFIX}")
}

/// `MxmlCompiler.getGeneratedName` path form: package components become
/// subdirectories under the generated directory (`a.b.C` →
/// `a/b/C<suffix>`), flat when the package is empty.
#[must_use]
pub fn generated_name(package: &str, class: &str, suffix: &str) -> String {
    if package.is_empty() {
        format!("{class}{suffix}")
    } else {
        format!("{}/{class}{suffix}", package.replace('.', "/"))
    }
}

/// Write one generated source when `-keep-generated` is on. Returns the
/// path written, or `None` when keeping is disabled.
#[must_use]
pub fn maybe_keep_generated(
    config: &PreLinkConfig,
    link_name: &str,
    renamed: bool,
    code: &str,
) -> Option<PathBuf> {
    if !config.keep_generated {
        return None;
    }
    let dir = config
        .generated_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("."));
    let disk = keep_name(link_name, renamed);
    let path = dir.join(&disk);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    std::fs::write(&path, code).ok()?;
    Some(path)
}
