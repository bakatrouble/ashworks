//! Payload compile: driver-compile the root sources (plus the
//! generated root class) and attach ABC payloads to catalog units.

use std::path::Path;

use crate::compc::args::CompcInvocation;
use crate::compc::config::Config;
use crate::compc::roots::Roots;
use crate::mxmlc::cli::driver_typed::DiagnosticCollector;

use super::Unit;
use crate::compc::roots::relative_dir;

fn norm_defs(unit: &ash_resolve::CompilationUnit) -> Vec<String> {
    unit.defs.definitions().map(|q| q.to_string()).collect()
}

/// The payload driver over the configured ASC adapter
/// (progress sink attached when supplied).
fn payload_driver<'a>(
    args: &CompcInvocation,
    config: &Config,
    asc: &'a ash_as3::adapters::AscAdapter,
    bench: &'a mut dyn ash_driver::Benchmark,
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
) -> ash_driver::Driver<'a> {
    ash_driver::Driver::new(
        super::cache_wire::driver_config(args, config),
        vec![asc as &dyn ash_resolve::SubCompiler],
        bench,
    )
    .with_progress_opt(progress.cloned())
}

/// Compile the root sources (plus the generated root class) through
/// the real driver and attach each unit's ABC payload, matched by
/// definition overlap. Any failure leaves payloads unset (the export
/// falls back to minimal ABCs, the pre-wiring behavior); the catalog
/// path above is parse-based and untouched either way.
#[expect(
    clippy::too_many_arguments,
    reason = "payload inputs threaded verbatim (roots + generated root + bench/stdout sinks)"
)]
pub(super) fn compile_payloads(
    args: &CompcInvocation,
    config: &Config,
    roots: &Roots,
    root_class: &str,
    root_text: &str,
    units: &mut [Unit],
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    records: Option<&DiagnosticCollector>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    bench: &mut dyn ash_driver::Benchmark,
) {
    use ash_as3::adapters::AscAdapter;
    use ash_prelink::codegen::PreLinkConfig;
    use ash_prelink::prelink::DependencyPreLink;
    use ash_resolve::{Source, SourcePath, SwcLibpath, SymbolTable};
    let libs = Path::new(&config.flexlib).join("libs");
    let player_dir = libs.join("player").join(&config.target_player);
    let mut dirs = vec![libs];
    if player_dir.is_dir() {
        dirs.push(player_dir);
    }
    // Port-only `-jobs`: the framework bulk load and the
    // driver hook below honor the same knob as `mxmlc`; the
    // libpath also carries it into per-path `load_one` dir scans.
    let jobs = args.effective_jobs();
    // Java `Compc.java:205` (`InitialSetup`) then
    // `CompilerSwcContext.load` entry (`start loading swcs`); the port's
    // flexlib load is the load boundary (catalog parse above is part of
    // the `Initial setup` span, mirroring mxmlc staging).
    bench.mark_plain("Initial setup:");
    bench.mark_total("start loading swcs");
    let Ok(mut libpath) = SwcLibpath::load_flat_with_jobs(&dirs, jobs) else {
        return;
    };
    let loaded = libpath.locations().len();
    bench.mark_plain(&format!("Loaded {loaded} SWCs:"));
    let mut symbols = SymbolTable::default();
    libpath.seed_symbols(&mut symbols);
    for swc in args
        .include_libraries
        .iter()
        .chain(config.library_path.iter())
    {
        if libpath.load_one(Path::new(swc)).is_ok() {
            libpath.seed_symbols(&mut symbols);
        }
    }
    let source_path =
        SourcePath::from_directories(args.source_path.clone(), config.allow_source_path_overlap);
    // compc `compiler.debug` defaults on (`DefaultsConfigurator
    // .loadCompcDefaults:81`): Debug* ops, debug names, go-to metadata.
    let mut asc = AscAdapter::new().with_source_path(source_path.clone());
    asc.debug = config.debug;
    asc.omit_trace_statements = config.omit_trace_statements;
    asc.optimize = config.optimize;
    asc.strict = config.strict;
    let mut driver = payload_driver(args, config, &asc, bench, progress);
    let mut sources: Vec<Source> = roots
        .sources
        .iter()
        .map(|root| {
            let mut source = Source::file(root.path.clone(), ash_resolve::mime::AS);
            source.relative_path = Some(relative_dir(&root.source_name));
            source
        })
        .collect();
    // Generated root TextFile source is non-debuggable in Java
    // (`CompcPreLink.java:396-401`): no Debug* ops, names/metadata stay.
    let mut root_source = Source::inline(
        format!("{root_class}.as"),
        ash_resolve::mime::AS,
        root_text.to_string(),
    );
    root_source.is_debuggable = false;
    sources.push(root_source);
    let mut pre_link = DependencyPreLink::new(source_path)
        .with_swc(libpath)
        .with_jobs(jobs)
        .with_config(PreLinkConfig {
            is_library: true,
            ..Default::default()
        });
    // Java `validateCompilationUnits` mark (`CompilerAPI.java:2385`,
    // details-gated), then `stopTime(PRECOMPILE)` (`Compc.java:359`)
    // just before `CompilerAPI.compile`.
    if ash_driver::benchmark_details_level(config.benchmark_compiler_details) > 0 {
        driver.benchmark.mark_total("validateCompilationUnits");
    }
    driver.benchmark.stop_timed("precompile");
    let compiled = driver.compile(sources, &mut symbols, &mut pre_link);
    // `Files:` count is the driver's final source list incl.
    // PreLink-pulled sources (`LinkInput.source_count`, Java
    // `OutputTime(sources.size())` at `CompilerAPI.java:1671`).
    if let Ok(input) = &compiled {
        let source_count = input.source_count;
        driver
            .benchmark
            .mark_plain(&format!("Files: {source_count} Time:"));
    }
    for line in driver.benchmark.drain_lines() {
        let _ = writeln!(stdout, "{line}");
    }
    // `displayWarnings` (`CompilerAPI.java:1449-1452`): this harvest
    // is compc's only driver compile, so overlap lines surface here
    // on the stderr channel `main` already plumbs in.
    for warning in &driver.warnings {
        let _ = writeln!(stderr, "{warning}\n");
    }
    if let Some(collector) = records {
        collector.extend(driver.warning_records.clone());
    }
    let Ok(input) = compiled else {
        return;
    };
    let norm = |defs: &[String]| -> std::collections::HashSet<String> {
        defs.iter().map(|d| d.replace(':', ".")).collect()
    };
    for unit in units.iter_mut() {
        if unit.abc.is_some() {
            continue;
        }
        let want = norm(&unit.defs);
        unit.abc = input
            .units
            .iter()
            .filter(|cu| cu.generated.bytes().is_some())
            .find(|cu| norm(&norm_defs(cu)).iter().any(|d| want.contains(d)))
            .and_then(|cu| cu.generated.bytes().map(<[u8]>::to_vec));
    }
}
