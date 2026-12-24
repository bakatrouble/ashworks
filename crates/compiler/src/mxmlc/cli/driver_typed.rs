//! Typed-entry driver seam: the post-parse path minus
//! argv parsing.

use std::process::ExitCode;

use ash_config::{LocaleOccurrence, TokenContext};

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

/// Typed-entry seams threaded through the post-parse
/// body: in-memory artifact capture, source overlays,
/// and the opt-in progress sink (all `None` on the
/// argv paths).
#[derive(Clone, Copy)]
pub(crate) struct TypedSeams<'a> {
    pub(crate) sink: Option<&'a crate::compile_api::ArtifactSink>,
    pub(crate) overlays: Option<&'a std::collections::BTreeMap<std::path::PathBuf, String>>,
    pub(crate) progress: Option<&'a std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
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
    ash_driver::structdiag::run_structured(
        format,
        "mxmlc",
        env!("CARGO_PKG_VERSION"),
        parsed.diagnostics_extras.diagnostics_output.as_deref(),
        stdout,
        stderr,
        |out, err| run_after_parse(parsed, &[], &tokens, locale_occurrences, seams, out, err),
    )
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
    ) {
        return Err(ExitCode::from(1));
    }
    // Multi-target mode: validate the `--target` specs against the
    // shared CLI surface (mixing, malformed values, output conflicts).
    // The config above resolved with no sibling `<target>-config.xml`
    // layer: one invocation, one shared config (see `multi_target`).
    if !parsed.output_extras.target.is_empty() {
        let specs = super::multi_target::validate_target_specs(parsed, stdout, stderr)?;
        return Ok((config, config_texts, loaded, specs));
    }
    // Exactly one file-spec (`Mxmlc`: OnlyOneSource / MustSpecifyTarget).
    let target: super::multi_target::TargetSpec = match parsed.file_specs.as_slice() {
        [one] => super::multi_target::TargetSpec::application(one.clone()),
        [] => {
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(
                stderr,
                "Error: a target file must be specified\n{}",
                super::help::HELP_SUFFIX
            );
            return Err(ExitCode::from(1));
        }
        _ => {
            // Interspersed defaults: a flag between two file specs
            // is `default arguments may not be interspersed`, not
            // `OnlyOneSource` (reference `CommandLineConfiguration`).
            if is_interspersed(raw, &parsed.file_specs) {
                let _ = write!(stdout, "{}", super::help::start_message());
                let _ = write!(
                    stderr,
                    "command line: Error: default arguments may not be interspersed with other options\n{}",
                    super::help::HELP_SUFFIX
                );
                return Err(ExitCode::from(1));
            }
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(
                stderr,
                "Error: only one source is allowed in the filespec\n{}",
                super::help::HELP_SUFFIX
            );
            return Err(ExitCode::from(1));
        }
    };
    Ok((config, config_texts, loaded, vec![target]))
}
