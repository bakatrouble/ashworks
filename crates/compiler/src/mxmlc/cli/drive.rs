//! Driver phase: build the adapters, run the real `flex-compiler-core`
//! driver over the staged roots, map failures to reference-shaped
//! diagnostics, then run the post-driver unresolved-dependency check.

use std::process::ExitCode;

use ash_driver::{Benchmark, Driver, LinkInput, SwcAdapter};
use ash_prelink::prelink::DependencyPreLink;
use ash_resolve::{CompileConfig, Source, SubCompiler, SymbolTable};

use super::framework;
use super::stage::Staged;
use crate::mxmlc::staging::ExtraConfig;
use crate::mxmlc::staging::FrameEntry;

/// Driver output plus everything [`super::assemble`] still needs.
pub(crate) struct Driven {
    pub(crate) link_input: LinkInput,
    pub(crate) symbols: SymbolTable,
    pub(crate) extra: ExtraConfig,
    pub(crate) locales: Vec<String>,
    pub(crate) theme_files: Vec<std::path::PathBuf>,
    pub(crate) framework_inputs: Option<std::sync::Arc<framework::FrameworkInputs>>,
    /// Strict `-frames.frame` entries (config + CLI merged).
    pub(crate) frames: Vec<FrameEntry>,
    /// Dynamic RSL link entries (empty when statically linked).
    pub(crate) rsl_links: Vec<ash_linker::RslLink>,
    /// `true` when RSLs are configured (loader logs `Required RSLs:`,
    /// loader-less targets warn and link statically).
    pub(crate) rsl_configured: bool,
    /// Bare `-runtime-shared-libraries` URLs (loader runtime list).
    pub(crate) runtime_urls: Vec<String>,
    /// Staged root count (benchmark `Files:` composition).
    pub(crate) root_count: usize,
    /// Source-path directories (embed resolution chains,
    /// `EmbedUtil.java:60-72`).
    pub(crate) source_path_dirs: Vec<std::path::PathBuf>,
}

/// Run the driver over the staged roots and the post-driver check.
/// Reference exit on diagnostics mirrors the rule: exit == number of
/// `Error:` lines.
#[expect(
    clippy::too_many_lines,
    reason = "driver phase sequence (stage → adapters → compile → post-checks) is one linear pipeline"
)]
pub(crate) fn run_driver(
    staged: Staged,
    request: &super::compile::CompileRequest<'_>,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    bench: &mut dyn Benchmark,
) -> Result<Driven, ExitCode> {
    let target = request.target;
    let strict = request.config.compiler.strict.value;
    let warnings = request.config.compiler.show_actionscript_warnings.value;
    let defines = super::compile::config_defines(request.args);
    // `--check` suppresses kept-source emission (single switch for
    // kept writes and no-emit adapter shapes); normal compiles untouched.
    let keep_generated =
        request.config.compiler.keep_generated_actionscript.value && !request.args.is_check_mode();
    let generated_dir = super::compile::generated_dir(request);
    let Staged {
        extra,
        locales,
        pre_probe,
        roots,
        theme_files,
        libpath,
        framework_inputs,
        symbols,
        source_path,
        frames,
        rsl_links,
        rsl_configured,
        runtime_urls,
        swc_version_offenders,
        compat_version,
        manifests,
        pending_warnings,
    } = staged;

    pre_driver_checks(target, text, &symbols, stderr, request.records)?;

    let keep_config = super::drive_keep_config::keep_config_for(
        request,
        keep_generated,
        generated_dir.clone(),
        &rsl_links,
        &runtime_urls,
        &frames,
        &theme_files,
        extra.preloader.as_deref(),
    );
    let (asc, mxml, css, fxg, i18n) = super::adapters::configured_adapters(
        request,
        strict,
        &defines,
        &source_path,
        &keep_config,
        &locales,
        &manifests,
    );
    let swc_adapter = SwcAdapter::new();
    let mut symbols = symbols;
    // Persistent per-unit cache: opt-in via
    // `--incremental-cache-dir`; `None` keeps the clean pipeline.
    let (cache_dir, cache_options) = super::cache_wire::cache_settings(
        request,
        strict,
        &defines,
        keep_generated,
        &locales,
        &source_path,
        &manifests,
    );
    // Slice 3: the directories `generate` probes (package-form
    // classes, named renderers) join the cache key material.
    let cache_source_path: Vec<std::path::PathBuf> = source_path
        .directories
        .iter()
        .map(std::path::PathBuf::from)
        .collect();

    let mut pre_link = match libpath {
        Some(libpath) => DependencyPreLink::new(source_path).with_swc(libpath),
        None => DependencyPreLink::new(source_path),
    }
    .with_jobs(request.args.effective_jobs())
    .with_config(keep_config);
    let root_count = count_roots(&roots);

    let driver_config = CompileConfig {
        conservative: false,
        strict,
        warnings,
        benchmark_details: ash_driver::benchmark_details_level(
            request.config.benchmark_compiler_details.value,
        ),
        incremental_cache_dir: cache_dir,
        incremental_options: cache_options,
        incremental_source_path: cache_source_path.clone(),
        source_overlays: request.overlays.cloned().unwrap_or_default(),
        jobs: request.args.effective_jobs(),
        max_errors: request.args.diagnostics_extras.effective_max_errors(),
        ..CompileConfig::default()
    };
    let mut driver = Driver::new(
        driver_config,
        vec![
            &asc as &dyn SubCompiler,
            &mxml,
            &swc_adapter,
            &i18n,
            &css,
            &fxg,
        ],
        bench,
    )
    .with_progress_opt(request.progress.cloned());
    let link_input = match driver.compile(roots, &mut symbols, &mut pre_link) {
        Ok(input) => input,
        Err(error) => {
            if let Some(records) = request.records {
                records.extend_from_error(&error);
            }
            // Java `compile` finally emits `OutputTime`
            // (`CompilerAPI.java:1671`) on the error return too, after
            // the marks up to the failure; the caller adds the
            // total/memory tail (`Mxmlc.java:455-456`).
            for line in driver.benchmark.drain_lines() {
                let _ = writeln!(stdout, "{line}");
            }
            driver
                .benchmark
                .mark_plain(&format!("Files: {} Time:", root_count + 4));
            for line in driver.benchmark.drain_lines() {
                let _ = writeln!(stdout, "{line}");
            }
            // `displayWarnings` (`CompilerAPI.java:1449-1452`) precede
            // compile diagnostics; logger block separator blank line.
            for warning in &driver.warnings {
                let _ = writeln!(stderr, "{warning}\n");
            }
            if let Some(collector) = request.records {
                collector.extend(driver.warning_records.clone());
            }
            super::driver_typed::collect_blocks(request.records, &pre_probe);
            let pre_probe_strings: Vec<String> = pre_probe
                .iter()
                .map(|block| {
                    let rendered = block.render();
                    rendered.strip_suffix('\n').unwrap_or(&rendered).to_string()
                })
                .collect();
            let mapped = super::drive_errors::map_driver_error(
                &error,
                target,
                text,
                pre_probe_strings,
                request.args.diagnostics_extras.effective_max_errors(),
                stdout,
                stderr,
            );
            // Lint pass is per-unit in the reference: warnings for
            // clean sibling units still print (after the error), the
            // errored target unit's warnings stay suppressed
            // (`As3Compiler.java:792-811` per-unit analyze4).
            let target_abs = super::all_warnings::absolutize(target);
            let siblings: Vec<&String> = pending_warnings
                .iter()
                .filter(|warning| !warning.starts_with(&target_abs))
                .collect();
            if !siblings.is_empty() {
                let _ = writeln!(stderr);
            }
            for warning in siblings {
                let _ = writeln!(stderr, "{warning}");
            }
            return Err(mapped);
        }
    };
    // Driver `benchmark2` marks print before the `Files:` line the
    // caller emits next (`OutputTime`); stdout order matches Java's
    // live log order.
    for line in driver.benchmark.drain_lines() {
        let _ = writeln!(stdout, "{line}");
    }
    // `displayWarnings` (overlap) precede compile diagnostics.
    for warning in &driver.warnings {
        let _ = writeln!(stderr, "{warning}\n");
    }
    if let Some(collector) = request.records {
        collector.extend(driver.warning_records.clone());
    }
    // Buffered stage lint warnings print only on a clean driver
    // compile (the reference Lint pass is skipped on errored units).
    for warning in &pending_warnings {
        let _ = writeln!(stderr, "{warning}");
    }
    print_unit_diagnostics(&link_input, request.records, stderr);
    super::drive_post::check_post_diagnostics(
        pre_probe,
        &link_input,
        target,
        &symbols,
        &swc_version_offenders,
        &compat_version,
        request.records,
        stderr,
    )?;

    Ok(Driven {
        link_input,
        symbols,
        extra,
        locales,
        theme_files,
        framework_inputs,
        frames,
        rsl_links,
        rsl_configured,
        runtime_urls,
        root_count,
        source_path_dirs: cache_source_path,
    })
}

/// Non-fatal unit diagnostics (CSS warnings) in driver order,
/// printed before post-driver errors (mirroring the reference,
/// which reports warnings regardless of later errors). Printing
/// here — not at assemble time — keeps them visible when
/// `check_post_diagnostics` short-circuits the compile.
fn print_unit_diagnostics(
    link_input: &LinkInput,
    records: Option<&super::driver_typed::DiagnosticCollector>,
    stderr: &mut dyn std::fmt::Write,
) {
    for unit in &link_input.units {
        for diag in &unit.diags {
            let _ = writeln!(stderr, "{diag}");
            if let (Some(collector), Some(record)) = (records, diag.record()) {
                collector.extend(vec![record.clone()]);
            }
        }
    }
}

/// AS/MXML roots among the staged sources (benchmark `Files:` count).
fn count_roots(roots: &[Source]) -> usize {
    roots
        .iter()
        .filter(|r| r.mime == ash_resolve::mime::AS || r.mime == ash_resolve::mime::MXML)
        .count()
}

/// Pre-driver rejections: root-level character data in MXML documents
/// and `[Managed]` classes missing their injected definitions.
fn pre_driver_checks(
    target: &str,
    text: &str,
    symbols: &SymbolTable,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&super::driver_typed::DiagnosticCollector>,
) -> Result<(), ExitCode> {
    if target.to_ascii_lowercase().ends_with(".mxml") {
        let errs = super::root_text::root_text_errors(target, text);
        if !errs.is_empty() {
            for err in &errs {
                let _ = writeln!(stderr, "{}", err.render());
                super::driver_typed::collect_block(records, err);
            }
            return Err(ExitCode::from(u8::try_from(errs.len()).unwrap_or(u8::MAX)));
        }
    }
    if let Some((body, count, typed)) =
        super::validate_stage::managed_definition_errors(target, text, symbols)
    {
        let _ = write!(stderr, "{body}");
        if let Some(collector) = records {
            collector.extend(typed);
        }
        return Err(ExitCode::from(count));
    }
    Ok(())
}
