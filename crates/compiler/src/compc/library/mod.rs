//! Library compile/export (`SwcAPI.exportSwc` → `Swc.buildLibrary` →
//! `SwcCache.export`).
//!
//! The pipeline compiles the resolved `-include-classes`/`-include-sources`
//! sources through the real AS3 parser, classifies their dependency sets,
//! copies `-include-libraries` SWC scripts, generates the synthetic
//! root class and writes `catalog.xml` + `library.swf` (ZIP archive or
//! `-directory=true` tree). The root is the RSL Sprite class when no
//! compiled unit carries a font, and the full `FlexModuleFactory`
//! body when one does (`CompcPreLink.java:360-405`).

use std::path::Path;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;
use ash_swc::{CatalogFile, SwcArchive, compute_sha256_hex};

use crate::compc::args::CompcInvocation;
use crate::compc::assets::{self, ExtraFile};
use crate::compc::config::Config;
use crate::compc::error::CompcError;
use crate::compc::order::{self, UnitDefs};
use crate::compc::roots::Roots;
use crate::mxmlc::cli::driver_typed::DiagnosticCollector;

pub(crate) mod bench_wire;
pub mod bundle_props;
pub(crate) mod bundles;
pub(crate) mod cache_wire;
pub(crate) mod catalog;
pub(crate) mod defs;
pub mod digest;
pub(crate) mod export;
pub mod factory;
pub(crate) mod payload;

use ash_as3::signature::asc::checksum;
pub use factory::root_source;

pub(super) struct Unit {
    pub(super) script_name: String,
    pub(super) defs: Vec<String>,
    pub(super) inheritance: Vec<String>,
    pub(super) checksum: Option<i64>,
    pub(super) modtime: i64,
    /// `[inheritance, signature, namespace, expression]` first-use order.
    pub(super) deps: [Vec<String>; 4],
    /// SWC-sourced scripts keep their catalog dependency list verbatim.
    pub(super) catalog_deps: Option<Vec<(String, String)>>,
    /// Compiled ABC payload (`None` until the Driver pass or SWC
    /// extraction fills it; export falls back to a minimal ABC).
    pub(super) abc: Option<Vec<u8>>,
    /// User source carries a font `[Embed]` (root-variant gate input).
    pub(super) has_font_embed: bool,
    /// Embedded font faces of the unit: `(family, bold, italic)`. They
    /// are the port's `List<DefineTag>` that Java's root factory
    /// emits into `info()` and `create()` (`PreLink.java:1572-1627,1843`).
    pub(super) font_faces: Vec<(String, bool, bool)>,
}

impl Unit {
    pub(super) fn empty(name: &str) -> Self {
        Self {
            script_name: name.to_string(),
            defs: Vec::new(),
            inheritance: Vec::new(),
            checksum: None,
            modtime: 0,
            deps: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            catalog_deps: None,
            abc: None,
            has_font_embed: false,
            font_faces: Vec::new(),
        }
    }
}

fn load_included(
    swc: &str,
    units: &mut Vec<Unit>,
    metadata: &mut Vec<String>,
) -> Result<(), CompcError> {
    let archive = SwcArchive::open(Path::new(swc)).map_err(|e| {
        CompcError::line(
            DiagnosticBlock::pathless_error(format!("unable to load SWC {swc}: {e}"))
                .with_code(ReportedCode::Config),
        )
    })?;
    let catalog = archive.parse_catalog().map_err(|e| {
        CompcError::line(
            DiagnosticBlock::pathless_error(format!("unable to read SWC {swc}: {e}"))
                .with_code(ReportedCode::Config),
        )
    })?;
    // Included scripts ride with their original ABC payloads (matched
    // by DoAbc2 name, the catalog script name).
    let payloads: std::collections::HashMap<String, Vec<u8>> = archive
        .library_bytes(ash_swc::LIBRARY_SWF)
        .map_or_else(Vec::new, ash_swc::library_script_payloads)
        .into_iter()
        .collect();
    for library in catalog.libraries.values() {
        for name in &library.metadata {
            if !metadata.contains(name) {
                metadata.push(name.clone());
            }
        }
        for script in &library.scripts {
            let deps = script
                .deps
                .iter()
                .map(|dep| (dep.id.clone(), dep.dep_type.clone().unwrap_or_default()))
                .collect();
            units.push(Unit {
                script_name: script.name.clone(),
                defs: script.defs.clone(),
                inheritance: Vec::new(),
                checksum: script.signature_checksum,
                modtime: script.modtime,
                deps: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
                catalog_deps: Some(deps),
                abc: payloads.get(&script.name).cloned(),
                has_font_embed: false,
                font_faces: Vec::new(),
            });
        }
    }
    Ok(())
}

fn root_class_name(units: &[Unit], config: &Config) -> String {
    let mut checksums: Vec<i64> = units.iter().filter_map(|u| u.checksum).collect();
    checksums.sort_unstable();
    let joined: String = checksums.iter().map(i64::to_string).collect();
    let sprite = format!(
        "_{}_flash_display_Sprite",
        compute_sha256_hex(joined.as_bytes())
    );
    // `CompcPreLink.java:231-239,367-393`: the root class is the generated
    // FlexModuleFactory when the compiled units carry font assets, and the
    // RSL Sprite root otherwise. Java has no enable flag — the font-asset
    // list alone decides the variant.
    let fonts_present = units.iter().any(|u| u.has_font_embed);
    if !fonts_present {
        return sprite;
    }
    // `CompcPreLink.java:256-267`: `uniqueRootClassName` over the compiled
    // unit closure; SWC catalogs stand in for Java's compiled units.
    let mut catalogs = digest::load_flexlib_catalogs(&config.flexlib);
    catalogs.extend(units.iter().map(unit_catalog_script));
    let seeds: Vec<String> = units.iter().flat_map(|u| u.defs.iter().cloned()).collect();
    let closure = digest::closure_digest(&seeds, &catalogs);
    digest::select_root_name(sprite, &closure, fonts_present)
}

fn unit_catalog_script(unit: &Unit) -> ash_swc::CatalogScript {
    let deps = unit.catalog_deps.clone().unwrap_or_else(|| {
        let kinds = ["i", "s", "n", "e"];
        unit.deps
            .iter()
            .zip(kinds)
            .flat_map(|(ids, kind)| ids.iter().map(move |id| (id.clone(), kind.to_string())))
            .collect()
    });
    ash_swc::CatalogScript {
        name: unit.script_name.clone(),
        modtime: unit.modtime,
        signature_checksum: unit.checksum,
        defs: unit.defs.clone(),
        deps,
    }
}

/// Build the library and write the configured output. On error the
/// Java finally tail still prints (`Compc.java:136-144`: no
/// postcompile stop when errors exist, total/memory always when a
/// benchmark was created); `--check` keeps its port-only tail
/// suppression.
pub fn build(
    args: &CompcInvocation,
    config: &Config,
    roots: &Roots,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), String> {
    build_with_sink(
        args,
        config,
        roots,
        BuildSeams {
            sink: None,
            progress: None,
            records: None,
        },
        stdout,
        stderr,
    )
    .map_err(|error| error.legacy_message())
}

/// [`build`] with the typed-entry artifact sink:
/// `Some` captures the primary output in memory instead of
/// writing it; `None` is the legacy disk path.
/// Typed-entry seams for one library build: in-memory
/// artifact capture and the opt-in progress sink (both
/// `None` on the argv path).
#[derive(Clone, Copy)]
pub(crate) struct BuildSeams<'a> {
    pub(crate) sink: Option<&'a crate::compile_api::ArtifactSink>,
    pub(crate) progress: Option<&'a std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    pub(crate) records: Option<&'a DiagnosticCollector>,
}

pub(crate) fn build_with_sink(
    args: &CompcInvocation,
    config: &Config,
    roots: &Roots,
    seams: BuildSeams<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), CompcError> {
    let mut session = bench_wire::BenchSession::new(config.benchmark);
    let result = build_library(args, config, roots, seams, stdout, stderr, session.bench());
    if result.is_err() && !args.is_check_mode() {
        bench_wire::finish_benchmark_on_error(session.bench(), stdout);
    }
    result
}

/// Build the library and write the configured output.
#[expect(
    clippy::too_many_lines,
    reason = "linear library pipeline (catalog → payloads → export → benchmark tail) split only by the stage helpers it calls"
)]
fn build_library(
    args: &CompcInvocation,
    config: &Config,
    roots: &Roots,
    seams: BuildSeams<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    bench: &mut dyn ash_driver::Benchmark,
) -> Result<(), CompcError> {
    let (sink, progress, records) = (seams.sink, seams.progress, seams.records);
    let mut units = catalog::compile_units(&roots.sources, args.effective_jobs())?;
    let mut metadata: Vec<String> = Vec::new();
    for swc in &args.include_libraries {
        load_included(swc, &mut units, &mut metadata)?;
    }
    // `-compiler.keep-as3-metadata`: user/config names union into the
    // catalog keep list (Java `SwcLibrary.addMetadata`).
    for name in &config.keep_as3_metadata {
        if !metadata.contains(name) {
            metadata.push(name.clone());
        }
    }
    let root_class = root_class_name(&units, config);
    let bundle_units = bundles::dependency_units(args, config);
    let font_faces: Vec<(String, bool, bool)> = units
        .iter()
        .flat_map(|unit| unit.font_faces.iter().cloned())
        .collect();
    let root_text = root_source(&root_class, &font_faces);
    let root_program = ash_asc_parser::parser::parse(&root_text).map_err(|e| {
        CompcError::line(
            DiagnosticBlock::pathless_error(format!("generated root class parse: {e}"))
                .with_code(ReportedCode::GeneratedCode),
        )
    })?;
    // The root checksum varies per case: `root_text` embeds
    // `root_class`, which is derived from the compiled unit
    // checksums, so a fixed pin is not valid here. The value is
    // written into the catalog signatureChecksum
    // (`flex2/compiler/swc/catalog/CatalogWriter.java:196`),
    // matching the release output.
    let root_checksum = checksum(&root_program, &root_text);
    let mut root_unit = Unit::empty(&root_class);
    root_unit.defs = vec![root_class.clone()];
    root_unit.inheritance = vec!["flash.display:Sprite".to_string()];
    root_unit.checksum = Some(i64::from(root_checksum));
    // Generated root source: Java's `TextFile` stamps it at construction
    // (`TextFile.java:30-33` via `CompcPreLink.java:396-401`).
    root_unit.modtime = export::generated_modtime();
    root_unit.deps = [
        vec!["flash.display:Sprite".to_string()],
        Vec::new(),
        vec!["AS3".to_string()],
        vec!["flash.system:Security".to_string()],
    ];
    let root_index = units.len();
    units.push(root_unit);
    units.extend(bundle_units);
    payload::compile_payloads(
        args,
        config,
        roots,
        &root_class,
        &root_text,
        &mut units,
        progress,
        records,
        stdout,
        stderr,
        bench,
    );
    // Java `startTime(POSTCOMPILE)` after `compile` (`Compc.java:370`),
    // before `SwcAPI.exportSwc`.
    bench.start_timed("postcompile");

    let inputs: Vec<UnitDefs> = units
        .iter()
        .map(|u| UnitDefs {
            defs: u.defs.clone(),
            inheritance: u.inheritance.clone(),
        })
        .collect();
    let external = export::external_def_count(&config.flexlib, &config.target_player);
    let visit = order::visit_order(&inputs, external, Some(root_index));
    let scripts = export::catalog_scripts(&units, &visit);
    let components = export::catalog_components(roots);
    let mut extras: Vec<ExtraFile> = assets::collect(args, roots)?;
    for rb in bundles::archive_files(args, config)? {
        if !extras.iter().any(|e| e.name == rb.name) {
            extras.push(rb);
        }
    }
    extras.sort_by(|a, b| a.name.cmp(&b.name));
    let files: Vec<CatalogFile> = extras
        .iter()
        .map(|e| CatalogFile {
            path: e.name.clone(),
            modtime: e.modtime,
        })
        .collect();
    let script_payloads: Vec<(String, Vec<u8>)> = scripts
        .iter()
        .zip(&visit)
        .map(|(script, &index)| {
            (
                script.name.clone(),
                units[index]
                    .abc
                    .clone()
                    .unwrap_or_else(ash_swc::minimal_abc),
            )
        })
        .collect();
    // `--check` (port-only, mirroring `mxmlc`): every
    // diagnostic-producing phase above has run (unit compile,
    // payloads, catalog assembly); the SWC/archive and report
    // writes are the only skipped tail.
    if !args.is_check_mode() {
        if let Some(sink) = progress {
            sink.phase(ash_driver::BuildPhase::Writing);
        }
        let output = args.output.as_deref().unwrap_or_default();
        // Java `benchmark("Exporting " + location + "...")` inside
        // `SwcAPI.exportSwc` (`SwcAPI.java:350`); printed before the
        // output progress line `write_output` emits.
        bench.mark_plain(&format!("Exporting {output}..."));
        bench_wire::drain_to(bench, stdout);
        export::write_output(
            args,
            output,
            sink,
            &scripts,
            &components,
            &files,
            &metadata,
            &script_payloads,
            &root_class,
            &extras,
            stdout,
        )?;
        export::write_placeholder(args.link_report.as_deref(), "<report>\n</report>\n");
        export::write_placeholder(args.size_report.as_deref(), "");
        bench_wire::finish_benchmark(bench, stdout);
    }
    Ok(())
}
