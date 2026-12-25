//! Parse-based catalog units (slice 13): per-root
//! `compile_unit` work is pure (read + parse one file), so
//! the catalog loop fans out over the port-only `-jobs`
//! knob. Results are collected in roots order and the
//! first error in roots order is returned — identical
//! observable behavior to the serial loop (the serial loop
//! stops at the first error; the parallel loop may have
//! read later files, which has no observable effect).

use std::path::Path;

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use super::{Unit, defs, digest, export, factory};
use crate::compc::deps;
use crate::compc::error::CompcError;
use crate::compc::roots::RootSource;
use ash_as3::signature::asc::checksum;

fn compile_unit(source_name: &str, path: &Path) -> Result<Unit, CompcError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        CompcError::line(
            DiagnosticBlock::pathless_error(format!("could not read '{}': {e}", path.display()))
                .with_code(ReportedCode::MissingSource),
        )
    })?;
    let program = ash_asc_parser::parser::parse(&text).map_err(|e| {
        CompcError::line(
            DiagnosticBlock::pathless_error(format!("{}: {e}", path.display()))
                .with_code(ReportedCode::Validation),
        )
    })?;
    let deps = deps::unit_dependencies(&program);
    let [inheritance, types, namespaces, expressions] = deps::split(&deps);
    let checksum = checksum(&program, &text);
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

/// Compile every root in roots order on the resolved pool
/// at every `jobs` (`1` = pool of one worker; empty roots =
/// trivial empty install). (always pool, never
/// inline; pool-build failure panics immediately.)
pub(super) fn compile_units(roots: &[RootSource], jobs: usize) -> Result<Vec<Unit>, CompcError> {
    let pool = crate::build_pool(crate::resolve_threads(jobs, roots.len()));
    let results: Vec<Result<Unit, CompcError>> = pool.install(|| {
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
    Ok(units)
}
