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

use flex_swc::{CatalogFile, SwcArchive, compute_sha256_hex};

use crate::args::CompcArgs;
use crate::assets::{self, ExtraFile};
use crate::config::Config;
use crate::deps;
use crate::order::{self, UnitDefs};
use crate::roots::Roots;

pub(crate) mod bundles;
pub(crate) mod cache_wire;
pub(crate) mod defs;
pub mod digest;
pub(crate) mod export;
pub mod factory;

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

fn compile_unit(source_name: &str, path: &Path) -> Result<Unit, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("could not read '{}': {e}", path.display()))?;
    let program =
        asc_frontend::parser::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let deps = deps::unit_dependencies(&program);
    let [inheritance, types, namespaces, expressions] = deps::split(&deps);
    let checksum = flex_as3::signature::asc::checksum(&program, &text);
    Ok(Unit {
        script_name: source_name.to_string(),
        defs: defs::top_level_defs(&program),
        inheritance: inheritance.clone(),
        checksum: Some(i64::from(checksum)),
        modtime: export::file_modtime(path),
        deps: [inheritance, types, namespaces, expressions],
        catalog_deps: None,
        abc: None,
        has_font_embed: digest::fonts_present_in_source(&text),
        font_faces: factory::font_faces(&text),
    })
}

fn load_included(
    swc: &str,
    units: &mut Vec<Unit>,
    metadata: &mut Vec<String>,
) -> Result<(), String> {
    let archive =
        SwcArchive::open(Path::new(swc)).map_err(|e| format!("unable to load SWC {swc}: {e}"))?;
    let catalog = archive
        .parse_catalog()
        .map_err(|e| format!("unable to read SWC {swc}: {e}"))?;
    // Included scripts ride with their original ABC payloads (matched
    // by DoAbc2 name, the catalog script name).
    let payloads: std::collections::HashMap<String, Vec<u8>> = archive
        .library_bytes(flex_swc::LIBRARY_SWF)
        .map_or_else(Vec::new, flex_swc::library_script_payloads)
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

fn unit_catalog_script(unit: &Unit) -> flex_swc::CatalogScript {
    let deps = unit.catalog_deps.clone().unwrap_or_else(|| {
        let kinds = ["i", "s", "n", "e"];
        unit.deps
            .iter()
            .zip(kinds)
            .flat_map(|(ids, kind)| ids.iter().map(move |id| (id.clone(), kind.to_string())))
            .collect()
    });
    flex_swc::CatalogScript {
        name: unit.script_name.clone(),
        modtime: unit.modtime,
        signature_checksum: unit.checksum,
        defs: unit.defs.clone(),
        deps,
    }
}

/// Compile the root sources (plus the generated root class) through
/// the real driver and attach each unit's ABC payload, matched by
/// definition overlap. Any failure leaves payloads unset (the export
/// falls back to minimal ABCs, the pre-wiring behavior); the catalog
/// path above is parse-based and untouched either way.
fn compile_payloads(
    args: &CompcArgs,
    config: &Config,
    roots: &Roots,
    root_class: &str,
    root_text: &str,
    units: &mut [Unit],
) {
    use flex_compiler_core::{
        AscAdapter, DependencyPreLink, Driver, NullBenchmark, PreLinkConfig, Source, SourcePath,
        SubCompiler, SwcLibpath, SymbolTable,
    };
    let libs = Path::new(&config.flexlib).join("libs");
    let player_dir = libs.join("player").join(&config.target_player);
    let mut dirs = vec![libs];
    if player_dir.is_dir() {
        dirs.push(player_dir);
    }
    // Port-only `-jobs` (FLEX-1): the framework bulk load and the
    // driver hook below honor the same knob as `mxmlc`; the
    // libpath also carries it into per-path `load_one` dir scans.
    let jobs = args.effective_jobs();
    let Ok(mut libpath) = SwcLibpath::load_flat_with_jobs(&dirs, jobs) else {
        return;
    };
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
    let source_path = SourcePath::from_directories(args.source_path.clone(), false);
    // compc `compiler.debug` defaults on (`DefaultsConfigurator
    // .loadCompcDefaults:81`): Debug* ops, debug names, go-to metadata.
    let mut asc = AscAdapter::new().with_source_path(source_path.clone());
    asc.debug = config.debug;
    asc.optimize = config.optimize;
    asc.strict = config.strict;
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        cache_wire::driver_config(args, config),
        vec![&asc as &dyn SubCompiler],
        &mut bench,
    );
    let mut sources: Vec<Source> = roots
        .sources
        .iter()
        .map(|root| {
            let mut source = Source::file(root.path.clone(), flex_compiler_core::mime::AS);
            source.relative_path = Some(crate::roots::relative_dir(&root.source_name));
            source
        })
        .collect();
    // Generated root TextFile source is non-debuggable in Java
    // (`CompcPreLink.java:396-401`): no Debug* ops, names/metadata stay.
    let mut root_source = Source::inline(
        format!("{root_class}.as"),
        flex_compiler_core::mime::AS,
        root_text.to_string(),
    );
    root_source.is_debuggable = false;
    sources.push(root_source);
    let mut pre_link = DependencyPreLink::new(source_path)
        .with_swc(libpath)
        .with_config(PreLinkConfig {
            is_library: true,
            ..Default::default()
        });
    let Ok(input) = driver.compile(sources, &mut symbols, &mut pre_link) else {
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
            .filter(|cu| cu.bytes.is_some())
            .find(|cu| norm(&cu.definitions).iter().any(|d| want.contains(d)))
            .and_then(|cu| cu.bytes.clone());
    }
}

/// Build the library and write the configured output.
pub fn build(
    args: &CompcArgs,
    config: &Config,
    roots: &Roots,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), String> {
    let _ = stderr;
    let mut units: Vec<Unit> = Vec::new();
    for root in &roots.sources {
        units.push(compile_unit(&root.source_name, &root.path)?);
    }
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
    let root_program = asc_frontend::parser::parse(&root_text)
        .map_err(|e| format!("generated root class parse: {e}"))?;
    // The root checksum varies per case: `root_text` embeds
    // `root_class`, which is derived from the compiled unit
    // checksums, so a fixed pin is not valid here. The value is
    // written into the catalog signatureChecksum
    // (`flex2/compiler/swc/catalog/CatalogWriter.java:196`),
    // matching the release output.
    let root_checksum = flex_as3::signature::asc::checksum(&root_program, &root_text);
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
    compile_payloads(args, config, roots, &root_class, &root_text, &mut units);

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
                    .unwrap_or_else(flex_swc::minimal_abc),
            )
        })
        .collect();
    let output = args.output.as_deref().unwrap_or_default();
    export::write_output(
        args,
        output,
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
    Ok(())
}
