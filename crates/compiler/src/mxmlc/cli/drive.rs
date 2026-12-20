//! Driver phase: build the adapters, run the real `flex-compiler-core`
//! driver over the staged roots, map failures to reference-shaped
//! diagnostics, then run the post-driver unresolved-dependency check.

use std::process::ExitCode;

use ash_driver::{Benchmark, Driver, LinkInput, SwcAdapter};
use ash_prelink::prelink::DependencyPreLink;
use ash_resolve::{
    CompileConfig, CompileError, Source, SubCompiler, SubCompilerFailureKind, SymbolTable,
};

use super::diagnostics;
use super::framework;
use super::stage::Staged;

/// Driver output plus everything [`super::assemble`] still needs.
pub(crate) struct Driven {
    pub(crate) link_input: LinkInput,
    pub(crate) symbols: SymbolTable,
    pub(crate) extra: crate::mxmlc::staging::ExtraConfig,
    pub(crate) locales: Vec<String>,
    pub(crate) theme_files: Vec<std::path::PathBuf>,
    pub(crate) framework_inputs: Option<std::sync::Arc<framework::FrameworkInputs>>,
    /// Strict `-frames.frame` entries (config + CLI merged).
    pub(crate) frames: Vec<crate::mxmlc::staging::FrameEntry>,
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

    pre_driver_checks(target, text, &symbols, stderr)?;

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
    );
    let link_input = match driver.compile(roots, &mut symbols, &mut pre_link) {
        Ok(input) => input,
        Err(error) => {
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
            let mapped = map_driver_error(&error, target, text, pre_probe, stdout, stderr);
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
    // Buffered stage lint warnings print only on a clean driver
    // compile (the reference Lint pass is skipped on errored units).
    for warning in &pending_warnings {
        let _ = writeln!(stderr, "{warning}");
    }
    print_unit_diagnostics(&link_input, stderr);
    super::drive_post::check_post_diagnostics(
        pre_probe,
        &link_input,
        target,
        &symbols,
        &swc_version_offenders,
        &compat_version,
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
fn print_unit_diagnostics(link_input: &LinkInput, stderr: &mut dyn std::fmt::Write) {
    for unit in &link_input.units {
        for diag in &unit.diags {
            let _ = writeln!(stderr, "{diag}");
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

/// Map a driver failure to reference-shaped stderr (component-type split,
/// prolog rejection, base-class fold, ASC diagnostics) with the matching
/// exit code.
pub(crate) fn map_driver_error(
    error: &CompileError,
    target: &str,
    text: &str,
    pre_probe: Vec<String>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Pre-rendered diagnostics (CSS / `[Embed]` / ASC syntax) print
    // verbatim with the reference exit rule (`Error:` count mod 256).
    if let CompileError::ReportedDiagnostics { body, errors, .. } = error {
        // `CompilerAPI.tooManyErrors` (errorCount > 100,
        // `flex2/compiler/CompilerAPI.java:4851`): info line on
        // stdout after the diagnostics.
        if *errors > 100 {
            let _ = writeln!(stdout, "Encountered too many errors!");
        }
        let _ = write!(stderr, "{body}");
        return ExitCode::from(u8::try_from(errors % 256).unwrap_or(u8::MAX));
    }
    let message = error.to_string();
    // `flex-mxml` codegen aborts on the first unresolvable component
    // while the reference reports every use site (`gfx-tags-tests`:
    // 3 errors, exit 3). The pre-driver probe already phrases each
    // site in the reference's per-case shape, so when it covers the
    // failing component the probe lines alone are emitted;
    // otherwise the driver's message is kept and the probe appends
    // the remaining sites.
    if let Some(name) = diagnostics::component_type_name(&message) {
        let type_marker = format!(": {name}.");
        let tag_marker = format!(":{name}>");
        let (hits, rest): (Vec<String>, Vec<String>) = pre_probe
            .into_iter()
            .partition(|line| line.contains(&type_marker) || line.contains(&tag_marker));
        let mut site_errors = if hits.is_empty() {
            vec![format!("{target}: Error: {message}")]
        } else {
            hits
        };
        site_errors.extend(rest);
        // Reference blocks are blank-line separated, no trailing
        // blank (`B1\n\nB2\n`).
        let _ = writeln!(stderr, "{}", site_errors.join("\n\n"));
        return ExitCode::from(u8::try_from(site_errors.len() % 256).unwrap_or(u8::MAX));
    }
    // Xerces `ContentIllegalInProlog` (`XMLDocumentScannerMMImpl.java:879`),
    // carried as a structured sub-compiler failure kind. The offending first
    // line and caret are rendered exactly as the reference prints them.
    if matches!(
        error,
        CompileError::SubCompilerFailed {
            kind: SubCompilerFailureKind::PrologRejected,
            ..
        }
    ) {
        let first = text.lines().next().unwrap_or("");
        let _ = writeln!(
            stderr,
            "{target}(1): col: 1 Error: Content is not allowed in prolog.\n\n{first}\n^"
        );
        return ExitCode::from(1);
    }
    // `flex-mxml` root-tag rejection mirrors
    // `InterfaceCompiler.BaseClassNotFound` (no excerpt, no column
    // — the reference prints one line).
    if let Some(detail) = diagnostics::base_class_error(&message) {
        let _ = writeln!(stderr, "{target}: Error: {detail}");
        return ExitCode::from(1);
    }
    // `asc-frontend` usage analysis aborts the driver on the first
    // failing phase with that phase's strict-method errors and
    // unresolved imports joined into one message; the reference
    // reports method errors as `file(line): col:` blocks with
    // excerpts + carets first, then each import as its own
    // `Definition ... could not be found.` error (exit == count).
    // Excerpts for non-target files (sibling sources the failing unit
    // pulled) are read off disk relative to the invocation
    // directory, falling back to the target's own directory.
    let file_text = |path: &str| -> Option<String> {
        if path == target {
            return Some(text.to_string());
        }
        if let Ok(body) = std::fs::read_to_string(path) {
            return Some(body);
        }
        let base = std::path::Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())?;
        let sibling = std::path::Path::new(target).parent()?.join(base);
        std::fs::read_to_string(sibling).ok()
    };
    if let Some((body, count)) =
        super::asc_blocks::render_asc_diagnostics(target, &message, text, &file_text)
    {
        // Same cumulative cap as the pre-rendered branch above:
        // `CompilerAPI.tooManyErrors` (`errorCount > 100`,
        // `CompilerAPI.java:4851`) logs the info line on stdout.
        if count > 100 {
            let _ = writeln!(stdout, "Encountered too many errors!");
        }
        let _ = write!(stderr, "{body}");
        return ExitCode::from(u8::try_from(count % 256).unwrap_or(u8::MAX));
    }
    // Import-only messages are handled by `render_asc_diagnostics`
    // above (same bytes as the old per-import loop).
    let _ = writeln!(stderr, "{target}: Error: {message}");
    ExitCode::from(1)
}

/// Pre-driver rejections: root-level character data in MXML documents
/// and `[Managed]` classes missing their injected definitions.
fn pre_driver_checks(
    target: &str,
    text: &str,
    symbols: &SymbolTable,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    if target.to_ascii_lowercase().ends_with(".mxml") {
        let errs = super::root_text::root_text_errors(target, text);
        if !errs.is_empty() {
            for err in &errs {
                let _ = writeln!(stderr, "{err}");
            }
            return Err(ExitCode::from(u8::try_from(errs.len()).unwrap_or(u8::MAX)));
        }
    }
    if let Some((body, count)) =
        super::validate_stage::managed_definition_errors(target, text, symbols)
    {
        let _ = write!(stderr, "{body}");
        return Err(ExitCode::from(count));
    }
    Ok(())
}
