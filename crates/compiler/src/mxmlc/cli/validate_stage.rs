//! Stage-time validation helpers (no `StartMessage`, no help suffix).
//!
//! Java: `PreLink` link-phase errors (`SwcNotLoaded` + `FilesNotRead`,
//! `ServicesDependenciesWrapper` channel validation) and `ConstantEvaluator`
//! / `FlowAnalyzer` rejections the single-file driver accepts. These run
//! after the config commit, so failures print bare `Error:` lines with
//! exit 1.

use ash_asc_semantics::semantics::validate::{CheckDiagnostic, DiagKind, check_sources};
use ash_config::FlexConfig;
use ash_prelink::codegen::DEFAULT_COMPATIBILITY_VERSION;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{ReportedCode, ReportedRecord, ReportedSeverity};

use super::all_warnings::sibling_sources;
use crate::mxmlc::staging::RslEntry;
use crate::mxmlc::staging::config::strip_xml_comments as config_strip_xml_comments;
use crate::mxmlc::staging::paths::resolve_entry;

/// AS3 semantic rejections the driver accepts (argument counts, bad
/// metadata, private access, override mismatches, unimplemented interface
/// methods, duplicate definitions — `ConstantEvaluator` / `FlowAnalyzer` /
/// `MetaDataEvaluator` parity). Runs over the target plus its sibling `.as`
/// sources with the real parser; unknown bases and off-path names stay
/// silent. Returns reference-shaped blocks for the post-driver check.
/// `kError_UnknownBaseClass` (`asc/src/java/macromedia/asc/embedding/
/// ErrorConstants.java:238`): an AS class needs the `Object` definition
/// that the layered external-library path supplies. When no config/CLI
/// entry declared it, the symbol table has no `Object` and the reference
/// fails at the first class. This is config-driven visibility, not a
/// parser check, so it runs after SWC staging.
#[must_use]
pub(crate) fn missing_base_class_diagnostic(
    target: &str,
    text: &str,
    symbols: &ash_resolve::SymbolTable,
) -> Option<DiagnosticBlock> {
    if symbols.lookup_str("Object").is_some() {
        return None;
    }
    let (path, _) = sibling_sources(target, text).into_iter().next()?;
    let diagnostic = CheckDiagnostic {
        path,
        line: 1,
        col: 1,
        body: "The definition of base class Object was not found.".to_string(),
        excerpt: text.lines().next().unwrap_or("").to_string(),
        kind: DiagKind::Error,
    };
    Some(super::asc_blocks::from_check_diagnostic(&diagnostic))
}

#[must_use]
pub(crate) fn as3_semantic_probe(target: &str, text: &str, strict: bool) -> Vec<DiagnosticBlock> {
    let refs = sibling_sources(target, text);
    let refs: Vec<(&str, &str)> = refs.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    check_sources(&refs, strict)
        .iter()
        .map(super::asc_blocks::from_check_diagnostic)
        .collect()
}

/// All AS3 warning blocks for the staged sources, merged in source
/// order: resolver `LintEvaluator` warnings (duplicate
/// variable/parameter names, assignment in conditional, missing type
/// declaration), validator lint warnings (function-as-value), text
/// scans (deprecations, `[Bindable]` evaluator), and remote-class
/// alias collisions. Open-world resolution warnings stay silent.
/// Stage-time RSL readability: an existing SWC file that yields no SWC
/// location fails like the reference `SwcNotLoaded` + `FilesNotRead` pair
/// (no `StartMessage`, no suffix). Returns the full stderr line.
#[must_use]
pub(crate) fn check_rsl_loadable(groups: &[RslEntry], flexlib: &str) -> Option<DiagnosticBlock> {
    for entry in groups {
        let resolved = resolve_entry(&entry.swc, flexlib);
        // The reference reports SWC faults against the canonical path.
        let resolved = if std::path::Path::new(&resolved).is_relative() {
            std::env::current_dir().map_or_else(
                |_| resolved.clone(),
                |cwd| cwd.join(&resolved).to_string_lossy().into_owned(),
            )
        } else {
            resolved
        };
        let path = std::path::Path::new(&resolved);
        if path.is_file() {
            let mut probe = ash_swc::SwcCache::new();
            if let Err(fault) = probe.load_path(path) {
                return Some(
                    DiagnosticBlock::pathless_error(format!(
                        "unable to load SWC {}: {fault}",
                        entry.swc
                    ))
                    .with_code(ReportedCode::Link),
                );
            }
        }
    }
    None
}

/// Stage-time services content: the first destination without channels.
/// Returns one clean diagnostic line (approved diagnostics rebless;
/// exit code 1 is preserved by the caller).
#[must_use]
pub(crate) fn check_services_content(values: &[String]) -> Option<DiagnosticBlock> {
    for services in values {
        for piece in services.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if let Ok(content) = std::fs::read_to_string(piece)
                && let Some(id) = services_destination_without_channels(&content)
            {
                return Some(
                    DiagnosticBlock::pathless_error(format!(
                        "destination '{id}' must specify at least one channel."
                    ))
                    .with_code(ReportedCode::PreLink),
                );
            }
        }
    }
    None
}

/// First `<destination id="…">` block without a `<channels>` child.
/// Quick-xml events: a `<channels>` element (any depth) before the
/// first `</destination>` counts; commented-out or prefix-named
/// tags no longer do, and an unclosed destination ends the scan
/// silently (no diagnostic), as the old scanner did. Empty
/// `<destination/>` elements are skipped (the old scanner only
/// acted on a later `</destination>`).
fn services_destination_without_channels(content: &str) -> Option<String> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    let mut reader = Reader::from_str(content);
    reader.config_mut().check_end_names = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == "destination" => {
                let mut id = String::new();
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == "id" {
                        id = attr.value.into_owned();
                        break;
                    }
                }
                let mut has_channels = false;
                let mut closed = false;
                loop {
                    match reader.read_event() {
                        Ok(Event::Start(en) | Event::Empty(en))
                            if en.name().as_ref() == "channels" =>
                        {
                            has_channels = true;
                        }
                        Ok(Event::End(en)) if en.name().as_ref() == "destination" => {
                            closed = true;
                            break;
                        }
                        Ok(Event::Eof) | Err(_) => break,
                        Ok(_) => {}
                    }
                }
                if !closed {
                    return None;
                }
                if !has_channels {
                    return Some(id);
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// First `<tag>value</tag>` bodies in `text` (attributes tolerated).
pub(crate) fn find_tag_values(text: &str, tag: &str) -> Vec<String> {
    // XML comments never reach the SAX handler: strip them so usage
    // examples inside `<!-- … -->` blocks (the SDK `flex-config.xml`
    // documents every var in comments) are not mistaken for values.
    let stripped;
    let text = if text.contains("<!--") {
        stripped = strip_xml_comments(text);
        &stripped
    } else {
        text
    };
    ash_config::xml_scan::tag_values(text, tag)
}

/// Remove `<!-- … -->` spans (shared with the staging scans; the
/// staging copy additionally preserves line numbers).
fn strip_xml_comments(text: &str) -> String {
    config_strip_xml_comments(text)
}

pub(crate) fn include_library_error(
    args: &super::arg_defs::mxmlc_arg_defs::MxmlcArgs,
) -> Option<DiagnosticBlock> {
    for value in &args.swc_rsl.compiler_include_libraries {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() && !std::path::Path::new(piece).exists() {
                return Some(
                    DiagnosticBlock::file_line(
                        "command line",
                        ReportedSeverity::Error,
                        format!("unable to open '{piece}'"),
                    )
                    .with_code(ReportedCode::Config),
                );
            }
        }
    }
    None
}

/// `-benchmark` load-boundary marks: `InitialSetup` plain
/// (`Mxmlc.java:165-168`) then `start loading swcs` total
/// (`CompilerSwcContext.java:86`), both before the SWC side loads.
pub(crate) fn benchmark_load_start(bench: &mut dyn ash_driver::Benchmark) {
    bench.mark_plain("Initial setup:");
    bench.mark_total("start loading swcs");
}

/// `LoadedSWCs` plain mark (`CompilerSwcContext.java:168`); the count
/// mirrors the loaded `SwcGroup` locations.
pub(crate) fn benchmark_loaded(bench: &mut dyn ash_driver::Benchmark, loaded: usize) {
    bench.mark_plain(&format!("Loaded {loaded} SWCs:"));
}

/// Staging-window tail: `validateCompilationUnits` total mark
/// (`CompilerAPI.java:2385`, details-gated), then
/// `stopTime(PRECOMPILE)` (`Mxmlc.java:301`) just before
/// `CompilerAPI.compile`; buffered lines print in mark order.
pub(crate) fn benchmark_finish_stage(
    bench: &mut dyn ash_driver::Benchmark,
    config: &FlexConfig,
    stdout: &mut dyn std::fmt::Write,
) {
    if ash_driver::benchmark_details_level(config.benchmark_compiler_details.value) > 0 {
        bench.mark_total("validateCompilationUnits");
    }
    bench.stop_timed("precompile");
    for line in bench.drain_lines() {
        let _ = writeln!(stdout, "{line}");
    }
}

/// `[Managed]` definition requirements (`ManagedExtension`): the
/// injected `mx.data:IManaged` / `mx.data.utils:Managed` types must
/// resolve in the seeded tables; each missing one errors twice (parse1
/// + analyze passes) at the file head.
#[must_use]
pub(crate) fn managed_definition_errors(
    target: &str,
    text: &str,
    symbols: &ash_resolve::SymbolTable,
) -> Option<(String, u8, Vec<ReportedRecord>)> {
    if !text.contains("[Managed]") && !text.contains("[Managed(") {
        return None;
    }
    let mut missing: Vec<&str> = Vec::new();
    for (colon, dotted) in [
        ("mx.data:IManaged", "mx.data.IManaged"),
        ("mx.data.utils:Managed", "mx.data.utils.Managed"),
    ] {
        if symbols.lookup_str(colon).is_none() && symbols.lookup_str(dotted).is_none() {
            missing.push(colon);
        }
    }
    if missing.is_empty() {
        return None;
    }
    let path = super::asc_blocks::display_path(target);
    let excerpt = text.lines().next().unwrap_or("");
    let mut blocks = Vec::new();
    for _ in 0..2 {
        for name in &missing {
            blocks.push(
                DiagnosticBlock::asc_block(
                    &path,
                    1,
                    1,
                    format!("Definition {name} could not be found."),
                    excerpt,
                )
                .with_code(ReportedCode::Validation),
            );
        }
    }
    let count = u8::try_from(blocks.len()).unwrap_or(u8::MAX);
    let (body, records) = join_blocks(&blocks);
    Some((body, count, records))
}

/// SWCs whose catalog `minimumSupportedVersion` exceeds the
/// compatibility version (`Versions` dependency check): unique seeded
/// SWC locations paired with that minimum.
#[must_use]
pub(crate) fn swc_version_check(
    symbols: &ash_resolve::SymbolTable,
    args: &super::arg_defs::mxmlc_arg_defs::MxmlcArgs,
) -> (String, Vec<(String, String)>) {
    let compat = args
        .compiler
        .compiler_mxml_compatibility_version
        .clone()
        .unwrap_or_else(|| DEFAULT_COMPATIBILITY_VERSION.to_string());
    (compat.clone(), swc_version_offenders(symbols, &compat))
}

fn swc_version_offenders(
    symbols: &ash_resolve::SymbolTable,
    compat: &str,
) -> Vec<(String, String)> {
    let mut locations: Vec<&ash_ids::Symbol> = symbols
        .definitions()
        .values()
        .filter(|loc| {
            loc.rsplit('.')
                .next()
                .is_some_and(|e| e.eq_ignore_ascii_case("swc"))
        })
        .collect();
    locations.sort();
    locations.dedup();
    let mut cache = ash_swc::SwcCache::new();
    let mut out = Vec::new();
    for loc in locations {
        let path = std::path::Path::new(loc.as_str());
        if cache.load(path).is_err() {
            continue;
        }
        let Some(swc) = cache.get(loc) else {
            continue;
        };
        let Some(min) = &swc.catalog.versions.minimum_version else {
            continue;
        };
        if version_gt(min, compat) {
            out.push((loc.as_str().to_string(), min.clone()));
        }
    }
    out
}

/// Dotted-numeric version compare (`99.0.0` > `4.16.0`).
fn version_gt(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.split('.')
            .map(|p| p.trim().parse::<u64>().unwrap_or(0))
            .collect()
    };
    let (pa, pb) = (parts(a), parts(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}
