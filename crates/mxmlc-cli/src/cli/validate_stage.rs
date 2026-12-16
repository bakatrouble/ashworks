//! Stage-time validation helpers (no `StartMessage`, no help suffix).
//!
//! Java: `PreLink` link-phase errors (`SwcNotLoaded` + `FilesNotRead`,
//! `ServicesDependenciesWrapper` channel validation) and `ConstantEvaluator`
//! / `FlowAnalyzer` rejections the single-file driver accepts. These run
//! after the config commit, so failures print bare `Error:` lines with
//! exit 1.

use asc_frontend::semantics::validate::{CheckDiagnostic, DiagKind};
use flex_compiler_core::codegen::DEFAULT_COMPATIBILITY_VERSION;
use flex_config::FlexConfig;

use super::all_warnings::sibling_sources;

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
    symbols: &flex_compiler_core::SymbolTable,
) -> Option<String> {
    if symbols.lookup("Object").is_some() {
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
    Some(diagnostic.to_reference_line())
}

#[must_use]
pub(crate) fn as3_semantic_probe(target: &str, text: &str, strict: bool) -> Vec<String> {
    let refs = sibling_sources(target, text);
    let refs: Vec<(&str, &str)> = refs.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    asc_frontend::semantics::validate::check_sources(&refs, strict)
        .iter()
        .map(asc_frontend::semantics::validate::CheckDiagnostic::to_reference_line)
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
pub(crate) fn check_rsl_loadable(
    groups: &[crate::staging::RslEntry],
    flexlib: &str,
) -> Option<String> {
    for entry in groups {
        let resolved = crate::staging::paths::resolve_entry(&entry.swc, flexlib);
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
            let mut probe = flex_swc::SwcCache::new();
            if let Err(fault) = probe.load_path(path) {
                return Some(format!("Error: unable to load SWC {}: {fault}", entry.swc));
            }
        }
    }
    None
}

/// Stage-time services content: the first destination without channels.
/// Returns one clean diagnostic line (approved diagnostics rebless;
/// exit code 1 is preserved by the caller).
#[must_use]
pub(crate) fn check_services_content(values: &[String]) -> Option<String> {
    for services in values {
        for piece in services.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if let Ok(content) = std::fs::read_to_string(piece)
                && let Some(id) = services_destination_without_channels(&content)
            {
                return Some(format!(
                    "Error: destination '{id}' must specify at least one channel."
                ));
            }
        }
    }
    None
}

/// First `<destination id="…">` block without a `<channels>` child.
fn services_destination_without_channels(content: &str) -> Option<String> {
    let mut rest = content;
    while let Some(at) = rest.find("<destination") {
        let body_start = at + "<destination".len();
        let Some(tag_end) = rest[body_start..].find('>') else {
            break;
        };
        let open_tag = &rest[body_start..body_start + tag_end];
        let id = open_tag
            .find("id=")
            .and_then(|i| {
                let q = open_tag[i + 3..].chars().next()?;
                if q != '"' && q != '\'' {
                    return None;
                }
                let after = &open_tag[i + 4..];
                after.find(q).map(|e| after[..e].to_string())
            })
            .unwrap_or_default();
        let inner_start = body_start + tag_end + 1;
        let Some(end_rel) = rest[inner_start..].find("</destination>") else {
            break;
        };
        let inner = &rest[inner_start..inner_start + end_rel];
        if !inner.contains("<channels") {
            return Some(id);
        }
        rest = &rest[inner_start + end_rel + "</destination>".len()..];
    }
    None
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
    let mut out = Vec::new();
    let mut rest = text;
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    while let Some(at) = rest.find(open.as_str()) {
        let mut start = at + open.len();
        let Some(gt) = rest[start..].find('>') else {
            break;
        };
        start += gt + 1;
        let Some(end_rel) = rest[start..].find(close.as_str()) else {
            break;
        };
        let value = rest[start..start + end_rel].trim().to_string();
        if !value.is_empty() {
            out.push(value);
        }
        rest = &rest[start + end_rel + close.len()..];
    }
    out
}

/// Remove `<!-- … -->` spans (an unterminated comment drops the rest,
/// like a SAX parser hitting EOF inside one).
fn strip_xml_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("<!--") {
        out.push_str(&rest[..at]);
        let Some(end_rel) = rest[at + 4..].find("-->") else {
            return out;
        };
        rest = &rest[at + 4 + end_rel + 3..];
    }
    out.push_str(rest);
    out
}

pub(crate) fn include_library_error(
    args: &super::config_args::mxmlc_args::MxmlcArgs,
) -> Option<String> {
    for value in &args.swc_rsl.compiler_include_libraries {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() && !std::path::Path::new(piece).exists() {
                return Some(format!("command line: Error: unable to open '{piece}'"));
            }
        }
    }
    None
}

/// `-benchmark` load-boundary marks: `InitialSetup` plain
/// (`Mxmlc.java:165-168`) then `start loading swcs` total
/// (`CompilerSwcContext.java:86`), both before the SWC side loads.
pub(crate) fn benchmark_load_start(bench: &mut dyn flex_compiler_core::Benchmark) {
    bench.mark_plain("Initial setup:");
    bench.mark_total("start loading swcs");
}

/// `LoadedSWCs` plain mark (`CompilerSwcContext.java:168`); the count
/// mirrors the loaded `SwcGroup` locations.
pub(crate) fn benchmark_loaded(bench: &mut dyn flex_compiler_core::Benchmark, loaded: usize) {
    bench.mark_plain(&format!("Loaded {loaded} SWCs:"));
}

/// Staging-window tail: `validateCompilationUnits` total mark
/// (`CompilerAPI.java:2385`, details-gated), then
/// `stopTime(PRECOMPILE)` (`Mxmlc.java:301`) just before
/// `CompilerAPI.compile`; buffered lines print in mark order.
pub(crate) fn benchmark_finish_stage(
    bench: &mut dyn flex_compiler_core::Benchmark,
    config: &FlexConfig,
    stdout: &mut dyn std::fmt::Write,
) {
    if flex_compiler_core::benchmark_details_level(config.benchmark_compiler_details.value) > 0 {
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
    symbols: &flex_compiler_core::SymbolTable,
) -> Option<(String, u8)> {
    if !text.contains("[Managed]") && !text.contains("[Managed(") {
        return None;
    }
    let mut missing: Vec<&str> = Vec::new();
    for (colon, dotted) in [
        ("mx.data:IManaged", "mx.data.IManaged"),
        ("mx.data.utils:Managed", "mx.data.utils.Managed"),
    ] {
        if symbols.lookup(colon).is_none() && symbols.lookup(dotted).is_none() {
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
            blocks.push(flex_compiler_core::adapters::report::asc_block(
                &path,
                1,
                1,
                &format!("Definition {name} could not be found."),
                excerpt,
            ));
        }
    }
    let count = u8::try_from(blocks.len()).unwrap_or(u8::MAX);
    Some((
        flex_compiler_core::adapters::report::join_blocks(&blocks),
        count,
    ))
}

/// SWCs whose catalog `minimumSupportedVersion` exceeds the
/// compatibility version (`Versions` dependency check): unique seeded
/// SWC locations paired with that minimum.
#[must_use]
pub(crate) fn swc_version_check(
    symbols: &flex_compiler_core::SymbolTable,
    args: &super::config_args::mxmlc_args::MxmlcArgs,
) -> (String, Vec<(String, String)>) {
    let compat = args
        .compiler
        .compiler_mxml_compatibility_version
        .clone()
        .unwrap_or_else(|| DEFAULT_COMPATIBILITY_VERSION.to_string());
    (compat.clone(), swc_version_offenders(symbols, &compat))
}

fn swc_version_offenders(
    symbols: &flex_compiler_core::SymbolTable,
    compat: &str,
) -> Vec<(String, String)> {
    let mut locations: Vec<&String> = symbols
        .definitions
        .values()
        .filter(|loc| {
            loc.rsplit('.')
                .next()
                .is_some_and(|e| e.eq_ignore_ascii_case("swc"))
        })
        .collect();
    locations.sort();
    locations.dedup();
    let mut cache = flex_swc::SwcCache::new();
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
            out.push((loc.clone(), min.clone()));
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
