//! Parse-based catalog units (slice 13): per-root
//! `compile_unit` work is pure (read + parse one file), so
//! the catalog loop fans out over the port-only `-jobs`
//! knob. Results are collected in roots order and the
//! first error in roots order is returned — identical
//! observable behavior to the serial loop (the serial loop
//! stops at the first error; the parallel loop may have
//! read later files, which has no observable effect).

use std::path::Path;

use super::{Unit, defs, digest, export, factory};
use crate::compc::deps;
use crate::compc::roots::RootSource;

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

/// Compile every root in roots order; at `jobs > 1` the
/// per-file parses run concurrently on an explicit pool
/// capped at `jobs` (pool-build failure degrades to the
/// serial loop, exactly as before).
pub(super) fn compile_units(roots: &[RootSource], jobs: usize) -> Result<Vec<Unit>, String> {
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    if jobs > 1
        && roots.len() > 1
        && let Ok(pool) = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs.min(roots.len()))
            .build()
    {
        let results: Vec<Result<Unit, String>> = pool.install(|| {
            use rayon::prelude::*;
            roots
                .par_iter()
                .map(|root| compile_unit(&root.source_name, &root.path))
                .collect()
        });
        let mut units = Vec::with_capacity(roots.len());
        for result in results {
            units.push(result?);
        }
        return Ok(units);
    }
    // FLEX-253: sequential parses on one spawned worker.
    crate::run_on_worker(|| {
        let mut units = Vec::with_capacity(roots.len());
        for root in roots {
            units.push(compile_unit(&root.source_name, &root.path)?);
        }
        Ok(units)
    })
}
