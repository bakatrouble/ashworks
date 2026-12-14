//! Post-driver checks: SWC `Versions` dependency compatibility
//! plus unresolved-dependency errors (reference exit == `Error:`
//! line count), extracted from `drive` for the layout cap.

use std::process::ExitCode;

use flex_compiler_core::{CompilationUnit, GeneratedKind, LinkInput, SymbolTable};

use super::framework;

/// PreLink-generated loader/FlexInit/watcher/bundle-info units:
/// produced during the PreLink pass itself (`PreLink.java:136-151`
/// `processInitClass`/`processLoaderClass`/
/// `processCompiledResourceBundleInfoClass` add their sources after
/// the version-check loop's inventory is fixed at `:230-273`), so
/// the reference's version check never sees them. Decided by the
/// creation-site kind stamped on the unit, not its source name.
fn is_prelink_generated_loader_unit(unit: &CompilationUnit) -> bool {
    matches!(
        unit.generated_kind,
        GeneratedKind::FlexInit
            | GeneratedKind::SystemManagerLoader
            | GeneratedKind::ModuleFactoryLoader
            | GeneratedKind::WatcherSetup
            | GeneratedKind::BundleInfo
    )
}

/// Attribution path for a unit's diagnostics: the target as given
/// for the root unit; generated source names verbatim (the
/// reference logs e.g. `_App_Styles.as` bare); absolutized for
/// path-like sibling sources.
fn unit_display_path(source_name: &str, target: &str) -> String {
    if source_name == target {
        super::asc_blocks::display_path(target)
    } else if source_name.contains('/') || source_name.contains('\\') {
        super::asc_blocks::display_path(source_name)
    } else {
        source_name.to_string()
    }
}

/// Post-driver diagnostics (reference exit == `Error:` line count):
/// the pre-probe lines plus one error per unsatisfied unit dependency.
pub(crate) fn check_post_diagnostics(
    pre_probe: Vec<String>,
    link_input: &LinkInput,
    target: &str,
    symbols: &SymbolTable,
    offenders: &[(String, String)],
    compat_version: &str,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    let mut errors: Vec<String> = Vec::new();
    errors.extend(pre_probe);
    // `Versions` dependency check: a depended-on definition whose SWC
    // minimum-supported-version exceeds the compatibility version errors
    // once per (dependency, SWC) pair.
    if !offenders.is_empty() {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for unit in &link_input.units {
            // Java checks only units compiled before the PreLink
            // version-check loop ("hand written" units): the
            // generated FlexInit/loader/watcher/bundle-info units
            // are produced by that same PreLink pass and never
            // checked. The generated Styles unit is compiled with
            // the document and IS checked (attributed to its own
            // generated source name).
            if is_prelink_generated_loader_unit(unit) {
                continue;
            }
            let display = unit_display_path(&unit.source_name, target);
            for dep in &unit.dependencies {
                let dotted = dep.replace(':', ".");
                let colon = dep.replace('.', ":");
                let loc = symbols
                    .lookup(dep)
                    .or_else(|| symbols.lookup(&dotted))
                    .or_else(|| symbols.lookup(&colon));
                let Some(loc) = loc else {
                    continue;
                };
                let Some((_, min)) = offenders.iter().find(|(l, _)| l == loc) else {
                    continue;
                };
                let shown_loc = super::asc_blocks::display_path(loc);
                let message = format!(
                    "{display}: Error: The dependency {dotted} from {shown_loc} has a minimum supported version of {min}, which is higher than the compatibility version, {compat_version}."
                );
                if seen.insert(message.clone()) {
                    errors.push(message);
                }
            }
        }
    }
    for unit in &link_input.units {
        // Import-like deps of this unit, for bare base-class resolution
        // (`import flash.display.*` + `extends MovieClip`, the basicLoader
        // shape: the reference qualifies through the wildcard import).
        let imports: Vec<&str> = unit
            .dependencies
            .iter()
            .map(String::as_str)
            .filter(|dep| dep.contains('.') || dep.contains(':'))
            .collect();
        for dep in &unit.dependencies {
            if !framework::dep_satisfied(dep, &imports, symbols, &link_input.units) {
                errors.push(format!(
                    "{target}: Error: Definition {dep} could not be found."
                ));
            }
        }
    }
    if !errors.is_empty() {
        let _ = write!(stderr, "{}", render_post_diagnostic_blocks(&errors));
        return Err(ExitCode::from(
            u8::try_from(errors.len() % 256).unwrap_or(u8::MAX),
        ));
    }
    Ok(())
}

/// Reference `DependencyWalker` diagnostics are separate blocks: each
/// `Error:` line is followed by a blank line, exactly like the ASC
/// diagnostics rendered by `asc_blocks`. Keeping them in one single-newline
/// run collapses the blocks when the harness canonicalizes diagnostics, so
/// render the trailing blank line here. Message text and error count are
/// untouched — only block separation changes.
#[must_use]
pub fn render_post_diagnostic_blocks(errors: &[String]) -> String {
    let mut out = String::new();
    for error in errors {
        out.push_str(error);
        out.push_str("\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::is_prelink_generated_loader_unit;
    use flex_compiler_core::{
        AscAdapter, CompileConfig, Driver, GeneratedKind, NoPreLink, NullBenchmark, Source,
        SubCompiler, SymbolTable,
    };

    /// Compile one generated source through the driver and return its
    /// exemption verdict (kind propagates Source → CompilationUnit).
    fn exempt(name: &str, kind: GeneratedKind) -> bool {
        let asc = AscAdapter::new();
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(
            CompileConfig::default(),
            vec![&asc as &dyn SubCompiler],
            &mut bench,
        );
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let source = Source::generated_with_kind(
            name,
            "package { public class _Main_mx_managers_SystemManager {} }",
            kind,
        );
        let link = driver
            .compile(vec![source], &mut symbols, &mut pre)
            .expect("unit compile");
        is_prelink_generated_loader_unit(&link.units[0])
    }

    #[test]
    fn exemption_keys_on_kind_not_name() {
        // Innocuous names, exempt kinds (fail-before: name rules
        // would have kept these in the version check).
        for kind in [
            GeneratedKind::FlexInit,
            GeneratedKind::SystemManagerLoader,
            GeneratedKind::ModuleFactoryLoader,
            GeneratedKind::WatcherSetup,
            GeneratedKind::BundleInfo,
        ] {
            assert!(exempt("zzz.as", kind), "{kind:?} must be exempt");
        }
        // Decisive names, non-exempt kinds (fail-before inverted):
        // the Styles unit IS version-checked in the reference.
        assert!(!exempt("_App_Styles.as", GeneratedKind::Styles));
        assert!(!exempt(
            "_App_FlexInit-generated.as",
            GeneratedKind::EmbedAsset
        ));
        assert!(!exempt(
            "_mx_managers_SystemManager.as",
            GeneratedKind::OtherGenerated
        ));
        assert!(!exempt(
            "_CompiledResourceBundleInfo-generated.as",
            GeneratedKind::None
        ));
    }
}
