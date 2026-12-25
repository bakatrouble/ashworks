//! Post-driver checks: SWC `Versions` dependency compatibility
//! plus unresolved-dependency errors (reference exit == `Error:`
//! line count), extracted from `drive` for the layout cap.

use std::process::ExitCode;

use ash_driver::LinkInput;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{CompilationUnit, GeneratedKind, ReportedCode, SymbolTable};

use super::framework;

/// PreLink-generated loader/FlexInit/watcher/bundle-info units:
/// produced during the PreLink pass itself (`PreLink.java:136-151`
/// `processInitClass`/`processLoaderClass`/
/// `processCompiledResourceBundleInfoClass` add their sources after
/// the version-check loop's inventory is fixed at `:230-273`), so
/// the reference's version check never sees them. Decided by the
/// creation-site kind stamped on the unit, not its source name.
#[must_use]
pub fn is_prelink_generated_loader_unit(unit: &CompilationUnit) -> bool {
    matches!(
        unit.generated.kind(),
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
#[expect(
    clippy::too_many_arguments,
    reason = "post-driver diagnostics thread target, symbols, compat and record sink inputs"
)]
pub(crate) fn check_post_diagnostics(
    pre_probe: Vec<DiagnosticBlock>,
    link_input: &LinkInput,
    target: &str,
    symbols: &SymbolTable,
    offenders: &[(String, String)],
    compat_version: &str,
    records: Option<&super::driver_typed::DiagnosticCollector>,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    let mut errors: Vec<DiagnosticBlock> = Vec::new();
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
            for dep in &unit.deps.list {
                let dotted = dep.name.to_string();
                let loc = symbols.lookup(&dep.name);
                let Some(loc) = loc else {
                    continue;
                };
                let Some((_, min)) = offenders.iter().find(|(l, _)| l == loc) else {
                    continue;
                };
                let shown_loc = super::asc_blocks::display_path(loc.as_str());
                let message = format!(
                    "The dependency {dotted} from {shown_loc} has a minimum supported version of {min}, which is higher than the compatibility version, {compat_version}."
                );
                if seen.insert(message.clone()) {
                    errors.push(
                        DiagnosticBlock::file_error(&display, message)
                            .with_code(ReportedCode::Link),
                    );
                }
            }
        }
    }
    for unit in &link_input.units {
        // Import-like deps of this unit, for bare base-class resolution
        // (`import flash.display.*` + `extends MovieClip`, the basicLoader
        // shape: the reference qualifies through the wildcard import).
        let import_names: Vec<String> = unit
            .deps
            .list
            .iter()
            .map(|dep| dep.name.to_string())
            .filter(|dep| dep.contains('.'))
            .collect();
        let imports: Vec<&str> = import_names.iter().map(String::as_str).collect();
        for dep in &unit.deps.list {
            let dotted = dep.name.to_string();
            if !framework::dep_satisfied(&dotted, &imports, symbols, &link_input.units) {
                errors.push(
                    DiagnosticBlock::file_error(
                        target,
                        format!("Definition {dotted} could not be found."),
                    )
                    .with_code(ReportedCode::Link),
                );
            }
        }
    }
    if !errors.is_empty() {
        super::driver_typed::collect_blocks(records, &errors);
        for error in &errors {
            let _ = write!(stderr, "{}", error.render());
            let _ = writeln!(stderr);
        }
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
