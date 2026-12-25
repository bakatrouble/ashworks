//! Assembly output writers (split from `assemble` for the layout cap):
//! the primary SWF, link report, progress line, and resource-bundle
//! list write.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use ash_config::FlexConfig;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::compile::CompileRequest;
use super::drive::Driven;
use super::driver_typed::DiagnosticCollector;
use super::link_report;

/// Artifacts for the output writer: link-report path, linked framework
/// scripts and the linked SWF bytes.
pub(super) struct EmitOutputs<'a> {
    pub(super) link_report: Option<&'a Path>,
    pub(super) framework: &'a [ash_linker::FrameworkScript],
    pub(super) swf_bytes: &'a [u8],
    pub(super) reachable: &'a HashSet<String>,
    pub(super) externs: &'a HashSet<String>,
    /// Configuration externs (CSS-module standard set): reported as `ext`,
    /// never as `missing`.
    pub(super) forced_externs: &'a HashSet<String>,
    /// `-include-inheritance-dependencies-only` (report `external-defs`
    /// gate).
    pub(super) inheritance_only: bool,
    /// Effective `-compiler.as3` (report `AS3` dep-edge gate).
    pub(super) as3: bool,
    /// Defs the traversal visited without linking (report `external-defs`
    /// gate).
    pub(super) traversed: &'a HashSet<String>,
    /// Closure externs first in `external-defs` (load-time RSL order).
    pub(super) extern_first: &'a HashSet<String>,
}

/// Write the output SWF, the link report and the progress line.
pub(super) fn write_outputs(
    driven: &Driven,
    config: &FlexConfig,
    request: &CompileRequest<'_>,
    outputs: &EmitOutputs<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let EmitOutputs {
        link_report,
        framework,
        swf_bytes,
        reachable,
        externs,
        forced_externs,
        inheritance_only,
        as3,
        traversed,
        extern_first,
    } = outputs;
    super::compile::report_phase(request, ash_driver::BuildPhase::Writing);
    // Per-target output resolution (explicit `-output`/config/derived,
    // with multi-target overrides): the single owner is `derived_output`.
    let output = super::compile::derived_output(request);
    if let Err(error) = crate::compile_api::write_primary(
        request.sink,
        Path::new(&output),
        swf_bytes,
        crate::compile_api::ArtifactKind::Swf,
    ) {
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            format!("cannot write '{output}': {error}"),
        )
        .with_code(ReportedCode::Output);
        let _ = writeln!(stderr, "{}", block.render());
        super::driver_typed::collect_block(request.records, &block);
        return ExitCode::from(2);
    }

    if let Some(report_path) = link_report {
        let ctx = driven.framework_inputs.as_ref().map(|inputs| &inputs.ctx);
        let theme_sources: HashSet<String> = driven
            .theme_files
            .iter()
            .map(|theme| theme.to_string_lossy().into_owned())
            .collect();
        if let Err(error) = std::fs::write(
            report_path,
            link_report::emit_link_report_with_rsls(
                &link_report::ReportRequest {
                    input: &driven.link_input,
                    framework,
                    ctx,
                    locales: &driven.locales,
                    theme_sources: &theme_sources,
                    reachable,
                    externs,
                    forced_externs,
                    inheritance_only: *inheritance_only,
                    debug: config.compiler.debug.value,
                    as3: *as3,
                    traversed,
                    extern_first,
                },
                &driven.rsl_links,
            ),
        ) {
            let block = DiagnosticBlock::pathless_line(
                ReportedSeverity::Error,
                format!(
                    "cannot write link-report '{}': {error}",
                    report_path.display()
                ),
            )
            .with_code(ReportedCode::Output);
            let _ = writeln!(stderr, "{}", block.render());
            super::driver_typed::collect_block(request.records, &block);
            return ExitCode::from(2);
        }
    }

    // Reference prints the output absolute (`<WORKDIR>/output.swf`);
    // relativize the runner's relative `-o=output.swf` for display.
    let shown = if Path::new(&output).is_absolute() {
        output
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(&output).to_string_lossy().into_owned()
    } else {
        output
    };
    let _ = writeln!(stdout, "{shown} ({} bytes)", swf_bytes.len());
    ExitCode::SUCCESS
}

/// `-resource-bundle-list` write (`UnableToResourceBundleList` warning
/// on failure, compile still succeeds).
pub(super) fn write_resource_bundle_list(
    driven: &Driven,
    args: &MxmlcArgs,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) {
    // `-resource-bundle-list` write (`UnableToResourceBundleList` warning
    // on failure, compile still succeeds).
    if let Some(list_path) = &args.swc_rsl.resource_bundle_list {
        let mut names: Vec<String> = Vec::new();
        for unit in &driven.link_input.units {
            for name in &unit.assets.resource_bundle_history {
                let name = name.to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        let body = if names.is_empty() {
            String::new()
        } else {
            format!("{}\n", names.join("\n"))
        };
        if std::fs::write(list_path, body).is_err() {
            let block = DiagnosticBlock::pathless_line(
                ReportedSeverity::Warning,
                format!("Unable to resource bundle list to {list_path}."),
            )
            .with_code(ReportedCode::Output);
            let _ = writeln!(stderr, "{}", block.render());
            super::driver_typed::collect_block(records, &block);
        }
    }
}
