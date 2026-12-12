//! Library compile/export (`SwcAPI.exportSwc` → `Swc.buildLibrary` →
//! `SwcCache.export`).
//!
//! The pipeline compiles the resolved `-include-classes`/`-include-sources`
//! sources through the real AS3 parser, classifies their dependency sets,
//! copies `-include-libraries` SWC scripts, generates the synthetic
//! `_<hash>_flash_display_Sprite` root class, and writes `catalog.xml` +
//! `library.swf` (ZIP archive or `-directory=true` tree).

use std::path::Path;
use std::time::UNIX_EPOCH;

use asc_frontend::ast as A;
use flex_swc::{CatalogFile, SwcArchive, compute_sha256_hex};

use crate::args::CompcArgs;
use crate::assets::{self, ExtraFile};
use crate::config::Config;
use crate::deps;
use crate::order::{self, UnitDefs};
use crate::roots::Roots;

mod export;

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
        }
    }
}

fn modtime(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn class_defs(program: &A::Program) -> Vec<String> {
    let Some(pkg) = program.packages.first() else {
        return Vec::new();
    };
    let prefix = pkg.name.as_deref().unwrap_or("");
    let mut out = Vec::new();
    for item in &pkg.items {
        if let A::PackageItem::Stmt(stmt) = item
            && let A::Stmt::Class(class) = stmt.as_ref()
        {
            out.push(if prefix.is_empty() {
                class.name.clone()
            } else {
                format!("{prefix}:{}", class.name)
            });
        }
    }
    out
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
        defs: class_defs(&program),
        inheritance: inheritance.clone(),
        checksum: Some(i64::from(checksum)),
        modtime: modtime(path),
        deps: [inheritance, types, namespaces, expressions],
        catalog_deps: None,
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
            });
        }
    }
    Ok(())
}

fn root_source(root_class: &str) -> String {
    format!(
        "package\n{{\n\nimport flash.display.Sprite;\nimport flash.system.Security;\n\n\
/**\n *  @private\n */\n[ExcludeClass]\npublic class {root_class}\n    \
extends flash.display.Sprite\n{{\n    public function {root_class}()\n    {{\n        super();\n    }}\n\n\
   /*\n    *  Calls Security.allowDomain() for the SWF associated with this RSL\n    \
*  @param a list of domains to trust. This parameter is passed to Security.allowDomain().\n    */\n   \
public function allowDomainInRSL(... domains):void\n   {{\n       Security.allowDomain.apply(null, domains);\n   }}\n\n\
   /*\n    *  Calls Security.allowInsecureDomain() for the SWF associated with this RSL\n    \
*  @param a list of domains to trust. This parameter is passed to Security.allowInsecureDomain().\n    */\n   \
public function allowInsecureDomainInRSL(... domains):void\n   {{\n       Security.allowInsecureDomain.apply(null, domains);\n   }}\n\
}}\n\n}}\n"
    )
}

fn root_class_name(units: &[Unit]) -> String {
    let mut checksums: Vec<i64> = units.iter().filter_map(|u| u.checksum).collect();
    checksums.sort_unstable();
    let joined: String = checksums.iter().map(i64::to_string).collect();
    let digest = compute_sha256_hex(joined.as_bytes());
    format!("_{digest}_flash_display_Sprite")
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
    let root_class = root_class_name(&units);
    let root_text = root_source(&root_class);
    let root_program = asc_frontend::parser::parse(&root_text)
        .map_err(|e| format!("generated root class parse: {e}"))?;
    let root_checksum = flex_as3::signature::asc::checksum(&root_program, &root_text);
    debug_assert_eq!(
        root_checksum, 1_498_774_417,
        "generated Sprite root checksum"
    );
    let mut root_unit = Unit::empty(&root_class);
    root_unit.defs = vec![root_class.clone()];
    root_unit.inheritance = vec!["flash.display:Sprite".to_string()];
    root_unit.checksum = Some(i64::from(root_checksum));
    root_unit.deps = [
        vec!["flash.display:Sprite".to_string()],
        Vec::new(),
        vec!["AS3".to_string()],
        vec!["flash.system:Security".to_string()],
    ];
    let root_index = units.len();
    units.push(root_unit);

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
    let extras: Vec<ExtraFile> = assets::collect(args, roots)?;
    let files: Vec<CatalogFile> = extras
        .iter()
        .map(|e| CatalogFile {
            path: e.name.clone(),
            modtime: 0,
        })
        .collect();
    let library_scripts: Vec<String> = scripts.iter().map(|s| s.name.clone()).collect();
    let output = args.output.as_deref().unwrap_or_default();
    export::write_output(
        args,
        output,
        &scripts,
        &components,
        &files,
        &metadata,
        &library_scripts,
        &root_class,
        &extras,
        stdout,
    )?;
    export::write_placeholder(args.link_report.as_deref(), "<report>\n</report>\n");
    export::write_placeholder(args.size_report.as_deref(), "");
    Ok(())
}
