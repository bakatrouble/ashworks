//! Typed-entry driver seam: the post-parse path minus
//! argv parsing.

use std::process::ExitCode;

use ash_config::{LocaleOccurrence, TokenContext};
use ash_driver::structdiag::render::emit_structured_with_records;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::driver::{LoadedConfigParts, LoadedDriverConfig, run_after_parse};
use super::is_interspersed;
use super::layer::token_context;

/// The locale scan `load_driver_config` layers with: the typed
/// entry's override when supplied, else the raw-argv scan (the
/// storage outlives the returned slice at the call site).
pub(crate) fn scanned_locale_for<'a>(
    raw: &[String],
    locale_override: Option<&'a [LocaleOccurrence]>,
    storage: &'a mut Vec<LocaleOccurrence>,
) -> &'a [LocaleOccurrence] {
    if let Some(occurrences) = locale_override {
        return occurrences;
    }
    *storage = ash_config::normalize::scan_locale_occurrences(raw);
    storage
}

/// Thread-safe collector for the typed records emitted during a typed
/// compile. The driver renders legacy text to stderr from the same
/// producer blocks; the compiler facade converts these records
/// directly into its diagnostics.
#[derive(Default)]
pub(crate) struct DiagnosticCollector {
    records: std::sync::Mutex<Vec<ash_resolve::ReportedRecord>>,
}

impl DiagnosticCollector {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Append a batch of typed records (stage warnings, errors).
    pub(crate) fn extend(&self, records: Vec<ash_resolve::ReportedRecord>) {
        if records.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.records.lock() {
            guard.extend(records);
        }
    }

    /// Clone every collected record (structured-output overlay; the
    /// facade still takes its own snapshot).
    pub(crate) fn snapshot(&self) -> Vec<ash_resolve::ReportedRecord> {
        self.records
            .lock()
            .map_or_else(|_| Vec::new(), |guard| guard.clone())
    }

    /// Take every collected record (compile finished).
    pub(crate) fn take(&self) -> Vec<ash_resolve::ReportedRecord> {
        self.records
            .lock()
            .map_or_else(|_| Vec::new(), |mut guard| std::mem::take(&mut *guard))
    }
}

/// Extend the typed-record collector (when present) with a block's
/// structured record.
pub(crate) fn collect_block(records: Option<&DiagnosticCollector>, block: &DiagnosticBlock) {
    if let Some(collector) = records {
        collector.extend(vec![block.record().clone()]);
    }
}

/// Extend the typed-record collector (when present) with every block's
/// structured record.
pub(crate) fn collect_blocks(records: Option<&DiagnosticCollector>, blocks: &[DiagnosticBlock]) {
    if let Some(collector) = records {
        collector.extend(blocks.iter().map(|b| b.record().clone()).collect());
    }
}

/// Typed-entry seams threaded through the post-parse
/// body: in-memory artifact capture, source overlays,
/// the opt-in progress sink, and the typed-diagnostic collector
/// (all `None` on the argv paths except the collector).
#[derive(Clone, Copy)]
pub(crate) struct TypedSeams<'a> {
    pub(crate) sink: Option<&'a crate::compile_api::ArtifactSink>,
    pub(crate) overlays: Option<&'a std::collections::BTreeMap<std::path::PathBuf, String>>,
    pub(crate) progress: Option<&'a std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    pub(crate) records: Option<&'a DiagnosticCollector>,
}

/// Typed-entry driver body: same post-parse path as
/// `driver::run_inner` minus argv parsing and the version/help
/// early exits (the facade validates/rejects those before
/// calling). `locale_occurrences` is the caller's equivalent of
/// the raw-argv locale scan (`None` = parsed-field fallback).
pub(crate) fn run_parsed_typed(
    parsed: &MxmlcArgs,
    custom_tokens: &[(String, String)],
    locale_occurrences: Option<&[LocaleOccurrence]>,
    seams: TypedSeams<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let tokens = token_context(parsed, custom_tokens);
    let format = ash_driver::structdiag::DiagnosticsFormat::from_flag(
        parsed.diagnostics.diagnostics_format.as_deref(),
    );
    let local = DiagnosticCollector::new();
    let collector = seams.records.unwrap_or(&local);
    let seams = TypedSeams {
        records: Some(collector),
        ..seams
    };
    let (code, captured) = ash_driver::structdiag::run_maybe_captured(format, stderr, |err| {
        run_after_parse(parsed, &[], &tokens, locale_occurrences, seams, stdout, err)
    });
    if captured.is_some() {
        let records = collector.snapshot();
        emit_structured_with_records(
            format,
            "mxmlc",
            env!("CARGO_PKG_VERSION"),
            &records,
            parsed.diagnostics_extras.diagnostics_output.as_deref(),
            stdout,
            stderr,
        );
    }
    code
}

/// Target resolution tail of `load_driver_config` (resource-module
/// shape, commit path errors, multi-target validation, then the
/// exactly-one-file-spec rule), split out for the layout cap.
pub(crate) fn resolve_driver_targets(
    parsed: &MxmlcArgs,
    parts: LoadedConfigParts,
    tokens: &TokenContext,
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<LoadedDriverConfig, ExitCode> {
    let LoadedConfigParts {
        config,
        config_texts,
        loaded_paths: loaded,
    } = parts;
    // Targetless resource-module compile (after `Loading`, no banner).
    // Multi-target specs are targets, so the targetless path is off.
    if let Some(result) = super::resource_module::resource_module_target(
        parsed.file_specs.is_empty() && parsed.output_extras.target.is_empty(),
        &parsed.swc_rsl.include_resource_bundles,
        &parsed.paths.source_path,
        &config.compiler.locale.value,
        stderr,
        records,
    ) {
        return result.map(|generated| {
            (
                config,
                config_texts,
                loaded.clone(),
                vec![super::multi_target::TargetSpec::application(generated)],
            )
        });
    }
    // Config-declared external/library entries must open at config
    // commit (Java `expandTokens`), before the missing-target check
    // below; `{locale}` expansions ride the same pass.
    if super::locale_paths::report_commit_path_errors(
        parsed,
        &config,
        &config_texts,
        &loaded,
        tokens,
        stdout,
        stderr,
        records,
    ) {
        return Err(ExitCode::from(1));
    }
    // Multi-target mode: validate the `--target` specs against the
    // shared CLI surface (mixing, malformed values, output conflicts).
    // The config above resolved with no sibling `<target>-config.xml`
    // layer: one invocation, one shared config (see `multi_target`).
    if !parsed.output_extras.target.is_empty() {
        let specs = super::multi_target::validate_target_specs(parsed, stdout, stderr, records)?;
        return Ok((config, config_texts, loaded, specs));
    }
    // Exactly one file-spec (`Mxmlc`: OnlyOneSource / MustSpecifyTarget).
    let target: super::multi_target::TargetSpec = match parsed.file_specs.as_slice() {
        [one] => super::multi_target::TargetSpec::application(one.clone()),
        [] => {
            let block = DiagnosticBlock::pathless_line(
                ReportedSeverity::Error,
                "a target file must be specified",
            )
            .with_code(ReportedCode::Usage);
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
            collect_block(records, &block);
            return Err(ExitCode::from(1));
        }
        _ => {
            // Interspersed defaults: a flag between two file specs
            // is `default arguments may not be interspersed`, not
            // `OnlyOneSource` (reference `CommandLineConfiguration`).
            if is_interspersed(raw, &parsed.file_specs) {
                let block = DiagnosticBlock::file_line(
                    "command line",
                    ReportedSeverity::Error,
                    "default arguments may not be interspersed with other options",
                )
                .with_code(ReportedCode::Usage);
                let _ = write!(stdout, "{}", super::help::start_message());
                let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
                collect_block(records, &block);
                return Err(ExitCode::from(1));
            }
            let block = DiagnosticBlock::pathless_line(
                ReportedSeverity::Error,
                "only one source is allowed in the filespec",
            )
            .with_code(ReportedCode::Usage);
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
            collect_block(records, &block);
            return Err(ExitCode::from(1));
        }
    };
    Ok((config, config_texts, loaded, vec![target]))
}
