//! `CompilerAPI.getExtraSources` bundle arm and
//! `CompilerAPI.checkResourceBundles` resolution pass.
//!
//! Registration mirrors `resolveResourceBundleName`
//! (`CompilerAPI.java:3962-4004`): each `resourceBundleHistory` entry
//! is split into `(namespaceURI, localPart)` and matched against the
//! compiled `.properties` units (the port's counterpart of
//! `findResourceBundle`'s source-list search,
//! `CompilerAPI.java:3278-3364`); the hit is recorded under the entry
//! verbatim via `SymbolTable.registerResourceBundle`
//! (`SymbolTable.java:386-395`, `put`: later registrations overwrite).
//! Resolution mirrors `checkResourceBundles`
//! (`CompilerAPI.java:4370-4393`, called from `compile` at `:1664`):
//! exact `findSourceByResourceBundleName` lookup
//! (`SymbolTable.java:416-419`), then the provider unit's top-level
//! definitions join `resource_bundles` (`CULinkable.java:47` unions
//! them into the script's deps). A unit never resolves a bundle to
//! itself: the port's I18n adapter records the bundle's own short
//! name in its history (`adapters/i18n/mod.rs:246`), and the
//! generated bundle class carries no self edge.

use std::collections::HashSet;

use crate::{CompilationUnit, CompileError, SymbolTable};

/// Register every unit's `resourceBundleHistory` entries against the
/// compiled `.properties` units (`getExtraSources` bundle arm,
/// `CompilerAPI.java:4262-4310`). Entries already registered keep
/// their first registration within this pass's scan order only when
/// no later unit re-registers the same name (Java `put` semantics).
pub(super) fn register_resource_bundles(units: &[CompilationUnit], symbols: &mut SymbolTable) {
    // Provider units in compile order: `(source_name, dotted path)`.
    let providers: Vec<(String, String)> = units
        .iter()
        .filter_map(|unit| {
            properties_identity(&unit.source_name).map(|dotted| (unit.source_name.clone(), dotted))
        })
        .collect();
    for unit in units {
        for name in &unit.assets.resource_bundle_history {
            let name_sym = name.name;
            if symbols
                .find_source_by_resource_bundle_name(name_sym)
                .is_some()
            {
                continue;
            }
            let (namespace, local) = split_bundle_name(name_sym.as_str());
            if let Some((source, _)) = providers
                .iter()
                .find(|(_, dotted)| bundle_matches(dotted, &namespace, &local))
            {
                symbols.register_resource_bundle(name_sym, source);
            }
        }
    }
}

/// `CompilerAPI.checkResourceBundles` (`CompilerAPI.java:4370-4393`):
/// resolve every unit's `resourceBundleHistory` through the
/// `SymbolTable` bundle registry and record the provider units'
/// top-level definitions in `resource_bundles`.
pub(super) fn check_resource_bundles(units: &mut [CompilationUnit], symbols: &SymbolTable) {
    let mut by_source: std::collections::HashMap<&str, Vec<String>> =
        std::collections::HashMap::new();
    for unit in units.iter() {
        by_source.insert(
            unit.source_name.as_str(),
            unit.defs.definitions().map(|q| q.to_string()).collect(),
        );
    }
    let resolved_per_unit: Vec<Vec<String>> = units
        .iter()
        .map(|unit| {
            let mut resolved: Vec<String> = Vec::new();
            for name in &unit.assets.resource_bundle_history {
                if let Some(source) = symbols.find_source_by_resource_bundle_name(name.name)
                    && source.as_str() != unit.source_name
                    && let Some(defs) = by_source.get(source.as_str())
                {
                    for def in defs {
                        if !resolved.contains(def) {
                            resolved.push(def.clone());
                        }
                    }
                }
            }
            resolved
        })
        .collect();
    for (unit, resolved) in units.iter_mut().zip(resolved_per_unit) {
        if !unit.assets.resource_bundle_history.is_empty() {
            unit.assets.resource_bundles = resolved
                .iter()
                .map(|d| ash_ids::QName::parse_any(d))
                .collect();
        }
    }
}

/// Split a bundle history entry into `(namespaceURI, localPart)` the
/// way `new QName(rbName)` does (`CompilerAPI.java:3977-3980`): the
/// last `:` or `.` separates the local part.
fn split_bundle_name(name: &str) -> (String, String) {
    match name.rfind([':', '.']) {
        Some(at) => (name[..at].to_string(), name[at + 1..].to_string()),
        None => (String::new(), name.to_string()),
    }
}

/// Whether the dotted `.properties` path (e.g.
/// `locale.en_US.MyBundle` for `locale/en_US/MyBundle.properties`)
/// provides `(namespace, local)`: the local part is the file stem and
/// the namespace, when present, must be a path suffix — the port's
/// counterpart of `SourceList.findSource(namespaceURI, localPart)`.
/// An unqualified entry matches any package, first provider wins.
fn bundle_matches(dotted_path: &str, namespace: &str, local: &str) -> bool {
    if namespace.is_empty() {
        return dotted_path.rsplit('.').next() == Some(local);
    }
    dotted_path.ends_with(&format!("{namespace}.{local}"))
}

/// Dotted path of a `.properties` source (extension stripped,
/// separators folded), or `None` for any other source.
fn properties_identity(source_name: &str) -> Option<String> {
    let trimmed = source_name.replace('\\', "/");
    let stem = trimmed.strip_suffix(".properties").or_else(|| {
        trimmed
            .get(..trimmed.len().saturating_sub(".properties".len()))
            .filter(|head| trimmed[head.len()..].eq_ignore_ascii_case(".properties"))
    })?;
    if stem.is_empty() || stem.rsplit('/').next().is_some_and(str::is_empty) {
        return None;
    }
    Some(stem.replace('/', "."))
}

/// One `getExtraSources` sweep (`CompilerAPI.java:4208-4368`):
/// bundle registration plus loader/extra-class resolution,
/// each unit visited once behind the `extraSources` workflow bit
/// (`:4241`, set at `:4367`).
///
/// Java graph-adds the defining source of each resolved
/// `loaderClass` (`:4243-4255`) and `extraClasses` entry
/// (`:4346-4364`), pulling it via `resolveMultiName`'s
/// `findDefinition` when unstaged, and logs
/// `UnableToResolveClass("factoryClass", ...)` (`:4257`) /
/// `UnableToResolveNeededClass` (`:4362`) on a miss — the
/// `errorCount > 0` check at `:1640-1644` then throws. The port
/// splits that across kernels: `DependencyPreLink::run` performs
/// the source-path pull for frame classes not otherwise provided
/// (census/staged/SWC), and this sweep surfaces whatever still
/// resolves nowhere as sourceless `Error:` diagnostics (the
/// rendering Java's logger gives a source-less `CompilerMessage`),
/// which the driver checks before the loop's batch, as at
/// `:1640-1644`. Generated-companion names for the unit's own
/// root (FlexInit/Styles/loader subclass shapes) never surface —
/// see `is_generated_companion`. The licensed arm (`:4316-4344`)
/// has no port producer; .
pub(super) fn get_extra_sources(
    units: &mut [CompilationUnit],
    symbols: &mut SymbolTable,
) -> Vec<CompileError> {
    register_resource_bundles(units, symbols);
    // Definition census (both folds) for the presence checks:
    // resolve phases register top-level definitions into
    // `symbols` (`driver/resolve.rs:137`), and SWC catalogs seed
    // both folds (`resolve/sources.rs:141-154`).
    let mut census: HashSet<String> = HashSet::new();
    for unit in units.iter() {
        for def in unit.defs.definitions() {
            census.insert(def.to_string());
            census.insert(def.colon().to_string());
        }
    }
    let mut errors: Vec<CompileError> = Vec::new();
    for unit in units.iter_mut() {
        if unit.workflow.has_extra_sources() {
            continue;
        }
        // Loader first, then the licensed arm, then extra classes —
        // Java's visit order (`CompilerAPI.java:4244-4260`, then
        // `:4316-4344`, then `:4346-4364`). The includes/externs
        // bookkeeping Java does in the licensed arm
        // (`configuration.getIncludes().add(handler)`,
        // `getExterns().remove(handler)`) has no port surface — handler
        // presence is the observable part (pull in PreLink, error here).
        if let Some(loader) = unit.context.get("frame.loader_class").map(str::to_string)
            && !class_resolves(&census, symbols, &loader)
            && !is_generated_companion(unit, &loader)
        {
            errors.push(unresolved(
                &unit.source_name,
                &format!("Unable to resolve a class for factoryClass: {loader}."),
            ));
        }
        for req in unit.assets.licensed_class_reqs.clone() {
            if !class_resolves(&census, symbols, &req.handler.to_string()) {
                errors.push(unresolved(
                    &unit.source_name,
                    &format!(
                        "Unable to resolve a class for RequiresLicense handler: {}.",
                        req.handler.colon()
                    ),
                ));
            }
        }
        for class in unit.defs.extra_classes().collect::<Vec<_>>() {
            let class = class.to_string();
            if !class_resolves(&census, symbols, &class) && !is_generated_companion(unit, &class) {
                errors.push(unresolved(
                    &unit.source_name,
                    &format!("Unable to resolve needed class: {class}."),
                ));
            }
        }
        unit.workflow.set_extra_sources();
    }
    errors
}

/// One sourceless `getExtraSources` resolution failure, rendered
/// the way Java's logger prints a source-less `CompilerMessage`
/// (`Error: <message>`, cf. the resource-bundle arm's rendering).
fn unresolved(source: &str, message: &str) -> CompileError {
    use ash_prelink::diag::{DiagnosticBlock, join_blocks};
    use ash_resolve::ReportedCode;
    let (body, records) = join_blocks(&[
        DiagnosticBlock::pathless_error(message).with_code(ReportedCode::ResourceBundle)
    ]);
    CompileError::ReportedDiagnostics {
        source: source.to_string(),
        body,
        errors: 1,
        records,
    }
}

/// Whether `class` names a generated companion of this unit's own
/// root — `_X_FlexInit`, `_X_Styles`, or the `_X_<factory>` loader
/// subclass (`DocumentBuilder.java:1264-1273` shapes, mirrored by
/// `codegen::flex_init_class`/`styles_class`/`loader_class`). These
/// names are PreLink generation machinery, not user classes: with
/// the frame-loader flag off (or a `NoPreLink` embedder) they are
/// absent by construction, and Java emits the `factoryClass`
/// metadata only when loader generation is on (`:1240-1244`), so a
/// miss here indicts configuration, not user code — never surface
/// it. User frame classes (the factory value itself on AS roots,
/// `[Frame(extraClass="user.Class")]`) never match these shapes.
///
/// The licensed arm (`:4316-4344`) was port-deferred while no
/// producer existed; `[RequiresLicense]` reqs are now scraped at
/// parse1 (`adapters/asc/parse1.rs`) and surface here.
fn is_generated_companion(unit: &CompilationUnit, class: &str) -> bool {
    let Some(raw) = unit.context.get("mxml.class") else {
        return false;
    };
    let main = raw.rsplit('.').next().unwrap_or(raw);
    if main.is_empty() {
        return false;
    }
    if class == crate::codegen::flex_init_class(main) || class == crate::codegen::styles_class(main)
    {
        return true;
    }
    // Loader subclass: `_{main}_{sanitized dotted factory}` — the
    // sanitized suffix keeps at least one `_` where a dot was.
    let prefix = format!("_{main}_");
    class
        .strip_prefix(&prefix)
        .is_some_and(|suffix| suffix.contains('_') && !suffix.contains('.'))
}

/// Presence check for one `loaderClass`/`extraClasses` name
/// (`resolveMultiName` hit, `CompilerAPI.java:4245-4255`): the
/// symbol registry (app registrations, SWC seeds) or the unit
/// definition census, in either dotted/colon fold.
fn class_resolves(census: &HashSet<String>, symbols: &SymbolTable, class: &str) -> bool {
    census.contains(class)
        || census.contains(&class.replace(':', "."))
        || symbols.lookup_str(class).is_some()
}
