//! Driver phase: build the adapters, run the real `flex-compiler-core`
//! driver over the staged roots, map failures to reference-shaped
//! diagnostics, then run the post-driver unresolved-dependency check.

use std::process::ExitCode;

use flex_compiler_core::{
    AscAdapter, CompileConfig, CompileError, CssAdapter, DependencyPreLink, Driver, FxgAdapter,
    I18nAdapter, LinkInput, MxmlAdapter, NullBenchmark, PreLinkConfig, SubCompiler, SwcAdapter,
    SymbolTable,
};

use super::diagnostics;
use super::framework;
use super::stage::Staged;

/// Driver output plus everything [`super::assemble`] still needs.
pub(crate) struct Driven {
    pub(crate) link_input: LinkInput,
    pub(crate) symbols: SymbolTable,
    pub(crate) extra: crate::staging::ExtraConfig,
    pub(crate) locales: Vec<String>,
    pub(crate) theme_files: Vec<std::path::PathBuf>,
    pub(crate) framework_inputs: Option<framework::FrameworkInputs>,
    /// Strict `-frames.frame` entries (config + CLI merged).
    pub(crate) frames: Vec<crate::staging::FrameEntry>,
    /// Dynamic RSL link entries (empty when statically linked).
    pub(crate) rsl_links: Vec<flex_linker::RslLink>,
    /// `true` when RSLs are configured (loader logs `Required RSLs:`,
    /// loader-less targets warn and link statically).
    pub(crate) rsl_configured: bool,
    /// Bare `-runtime-shared-libraries` URLs (loader runtime list).
    pub(crate) runtime_urls: Vec<String>,
}

/// Run the driver over the staged roots and the post-driver check.
/// Reference exit on diagnostics mirrors the rule: exit == number of
/// `Error:` lines.
#[allow(
    clippy::too_many_arguments,
    reason = "the driver phase threads staged inputs plus the resolved strict/debug/keep flags and output sinks in one call"
)]
pub(crate) fn run_driver(
    staged: Staged,
    strict: bool,
    target: &str,
    text: &str,
    keep_generated: bool,
    generated_dir: &std::path::Path,
    debug: bool,
    keep_as3_metadata: &[String],
    stderr: &mut dyn std::fmt::Write,
) -> Result<Driven, ExitCode> {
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
    } = staged;

    // `-keep-generated-actionscript` (resolved config + output-relative
    // generated dir): one config shared by the PreLink batch and the
    // per-adapter kept-write sites.
    let keep_config = PreLinkConfig {
        keep_generated,
        generated_dir: Some(generated_dir.to_path_buf()),
        ..PreLinkConfig::default()
    };
    let mut asc = AscAdapter::new();
    asc.debug = debug;
    asc.keep_embed_metadata = keep_as3_metadata.iter().any(|name| name == "Embed");
    let mxml =
        MxmlAdapter::with_source_path(source_path.clone()).with_keep_generated(keep_config.clone());
    let css = CssAdapter::new().with_keep_generated(keep_config.clone());
    let fxg = FxgAdapter::with_source_path(source_path.clone());
    let swc_adapter = SwcAdapter::new();
    let i18n = I18nAdapter::with_locales(locales.clone()).with_keep_generated(keep_config.clone());
    let mut benchmark = NullBenchmark;
    let mut symbols = symbols;

    let mut pre_link = match libpath {
        Some(libpath) => DependencyPreLink::new(source_path).with_swc(libpath),
        None => DependencyPreLink::new(source_path),
    }
    .with_config(keep_config);

    let driver_config = CompileConfig {
        conservative: false,
        strict,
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
        &mut benchmark,
    );
    let link_input = match driver.compile(roots, &mut symbols, &mut pre_link) {
        Ok(input) => input,
        Err(error) => return Err(map_driver_error(&error, target, text, pre_probe, stderr)),
    };
    check_post_diagnostics(pre_probe, &link_input, target, &symbols, stderr)?;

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
    })
}

/// Map a driver failure to reference-shaped stderr (component-type split,
/// prolog rejection, base-class fold, ASC diagnostics) with the matching
/// exit code.
fn map_driver_error(
    error: &CompileError,
    target: &str,
    text: &str,
    pre_probe: Vec<String>,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Pre-rendered reference-shaped diagnostics (CSS / `[Embed]` / ASC
    // syntax): the body is already exact, so it prints verbatim with the
    // reference exit rule (exit == `Error:` count mod 256).
    if let CompileError::ReportedDiagnostics { body, errors, .. } = error {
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
    // `quick-xml` prolog rejection, reference-shaped (with the
    // offending first line and caret, as the reference prints).
    if message
        .to_lowercase()
        .contains("content is not allowed in prolog")
    {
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
    // pulled in) are read off disk relative to the invocation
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
        let _ = write!(stderr, "{body}");
        return ExitCode::from(count);
    }
    // Import-only messages are handled by `render_asc_diagnostics`
    // above (same bytes as the old per-import loop).
    let _ = writeln!(stderr, "{target}: Error: {message}");
    ExitCode::from(1)
}

/// Post-driver diagnostics (reference exit == `Error:` line count):
/// the pre-probe lines plus one error per unsatisfied unit dependency.
fn check_post_diagnostics(
    pre_probe: Vec<String>,
    link_input: &LinkInput,
    target: &str,
    symbols: &SymbolTable,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    let mut errors: Vec<String> = Vec::new();
    errors.extend(pre_probe);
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
        for error in &errors {
            let _ = writeln!(stderr, "{error}");
        }
        return Err(ExitCode::from(
            u8::try_from(errors.len() % 256).unwrap_or(u8::MAX),
        ));
    }
    Ok(())
}
