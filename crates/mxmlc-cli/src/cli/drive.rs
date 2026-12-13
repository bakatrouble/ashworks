//! Driver phase: build the adapters, run the real `flex-compiler-core`
//! driver over the staged roots, map failures to reference-shaped
//! diagnostics, then run the post-driver unresolved-dependency check.

use std::process::ExitCode;

use flex_compiler_core::{
    CompileConfig, CompileError, DependencyPreLink, Driver, LinkInput, NullBenchmark,
    PreLinkConfig, Source, SubCompiler, SwcAdapter, SymbolTable,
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
    /// `-projector` set: derived output takes the `.exe` extension.
    pub(crate) projector_exe: bool,
    /// Staged root count (benchmark `Files:` composition).
    pub(crate) root_count: usize,
}

/// Run the driver over the staged roots and the post-driver check.
/// Reference exit on diagnostics mirrors the rule: exit == number of
/// `Error:` lines.
pub(crate) fn run_driver(
    staged: Staged,
    request: &super::compile::CompileRequest<'_>,
    text: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<Driven, ExitCode> {
    let target = request.target;
    let strict = request.config.compiler.strict.value;
    let defines = super::compile::config_defines(request.args);
    let keep_generated = request.config.compiler.keep_generated_actionscript.value;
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
        projector_exe,
        swc_version_offenders,
        compat_version,
        manifests,
    } = staged;

    pre_driver_checks(target, text, &symbols, stderr)?;

    let keep_config = keep_config_for(
        request,
        keep_generated,
        generated_dir.clone(),
        &rsl_links,
        &runtime_urls,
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
    let mut benchmark = NullBenchmark;
    let mut symbols = symbols;

    let mut pre_link = match libpath {
        Some(libpath) => DependencyPreLink::new(source_path).with_swc(libpath),
        None => DependencyPreLink::new(source_path),
    }
    .with_config(keep_config);
    let root_count = count_roots(&roots);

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
        Err(error) => {
            return Err(map_driver_error(
                &error, target, text, pre_probe, stdout, stderr,
            ));
        }
    };
    check_post_diagnostics(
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
        projector_exe,
        root_count,
    })
}

/// AS/MXML roots among the staged sources (benchmark `Files:` count).
fn count_roots(roots: &[Source]) -> usize {
    roots
        .iter()
        .filter(|r| {
            r.mime == flex_compiler_core::mime::AS || r.mime == flex_compiler_core::mime::MXML
        })
        .count()
}

/// Map a driver failure to reference-shaped stderr (component-type split,
/// prolog rejection, base-class fold, ASC diagnostics) with the matching
/// exit code.
fn map_driver_error(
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
        // `CompilerAPI.tooManyErrors` (errorCount > 100): info line on
        // stdout after the diagnostics (mu-as-errburst).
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

/// Pre-driver rejections: root-level character data in MXML documents
/// and `[Managed]` classes missing their injected definitions (p47).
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

/// Post-driver diagnostics (reference exit == `Error:` line count):
/// the pre-probe lines plus one error per unsatisfied unit dependency.
fn check_post_diagnostics(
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
        let display = super::asc_blocks::display_path(target);
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for unit in &link_input.units {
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
        for error in &errors {
            let _ = writeln!(stderr, "{error}");
        }
        return Err(ExitCode::from(
            u8::try_from(errors.len() % 256).unwrap_or(u8::MAX),
        ));
    }
    Ok(())
}

/// Shared PreLink/adapter kept-write config (resolved keep flag + dir).
fn keep_config_for(
    request: &super::compile::CompileRequest<'_>,
    keep_generated: bool,
    generated_dir: std::path::PathBuf,
    rsl_links: &[flex_linker::RslLink],
    runtime_urls: &[String],
) -> PreLinkConfig {
    PreLinkConfig {
        keep_generated,
        generated_dir: Some(generated_dir),
        include_classes: super::swc_flags::include_class_list(&request.args.swc.includes),
        services: super::swc_flags::services_config(&request.args.swc.compiler_services),
        // Loader `cdRsls`/`placeholderRsls` rows (required flags are
        // marked at harvest time from unit contributions).
        rsls: rsl_links
            .iter()
            .map(|link| flex_compiler_core::generated::PreLinkRsl {
                swc: link.swc.clone(),
                url: link.rsl_url.clone(),
                policy_file_url: link.policy_file_url.clone(),
                digest: link.digest.clone(),
                signed: link.signed,
                required: false,
            })
            .collect(),
        // Bare `-runtime-shared-libraries` URLs (loader `rsls` entry).
        runtime_urls: runtime_urls.to_vec(),
        // Effective compatibility version (mirrors `swc_version_check`
        // defaulting): the loader's `FlexVersion` string and the
        // payload compat gates read this field.
        compatibility_version: Some(
            request
                .args
                .swc
                .compiler_mxml_compatibility_version
                .clone()
                .unwrap_or_else(|| "4.16.0".to_string()),
        ),
        ..PreLinkConfig::default()
    }
}
