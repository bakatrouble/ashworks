//! Export phase: catalog assembly (`CatalogWriter`) and output writing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;
use ash_swc::{
    CatalogComponent, CatalogFile, CatalogInput, CatalogScript, SwcArchive,
    assemble_archive_with_payloads, compute_sha256_hex, library_swf_with_payloads, render,
};

use super::Unit;
use crate::compc::args::CompcInvocation;
use crate::compc::assets::ExtraFile;
use crate::compc::error::CompcError;
use crate::compc::order;
use crate::compc::roots::Roots;
use ash_swc::write::dostime::repro_epoch_millis;

/// Catalog `mod` stamp for an on-disk origin: the reproducible
/// epoch (`SOURCE_DATE_EPOCH` or `0`). The reference stamps
/// the origin file's mtime (`LocalFile.java:129-132`), but an mtime
/// is a checkout artifact (fresh copies differ per machine/run),
/// so identical inputs would not stay byte-identical; the
/// comparator masks `mod`. The `path` parameter is retained for
/// call-site stability.
pub(crate) fn file_modtime(path: &Path) -> i64 {
    let _ = path;
    repro_epoch_millis()
}

/// Stamp for generated (in-memory) sources: the reproducible epoch
/// (`SOURCE_DATE_EPOCH` or `0`). The reference stamps the
/// generation instant (`io/TextFile.java:30-33` via
/// `CompcPreLink.java:396-401`); that made every compc run differ.
pub(crate) fn generated_modtime() -> i64 {
    repro_epoch_millis()
}

pub(super) fn external_def_count(flexlib: &str, player: &str) -> usize {
    const FALLBACK: usize = 257;
    let path = Path::new(flexlib)
        .join("libs/player")
        .join(player)
        .join("playerglobal.swc");
    let Ok(archive) = SwcArchive::open(&path) else {
        return FALLBACK;
    };
    let Ok(catalog) = archive.parse_catalog() else {
        return FALLBACK;
    };
    let Some(library) = catalog.libraries.values().next() else {
        return FALLBACK;
    };
    let mut def_script: HashMap<&str, usize> = HashMap::new();
    let mut deps: Vec<Vec<&str>> = Vec::new();
    let mut def_lists: Vec<Vec<&str>> = Vec::new();
    for (index, script) in library.scripts.iter().enumerate() {
        for def in &script.defs {
            def_script.insert(def.as_str(), index);
        }
        def_lists.push(script.defs.iter().map(String::as_str).collect());
        deps.push(script.deps.iter().map(|d| d.id.as_str()).collect());
    }
    let Some(&start) = def_script.get("flash.display:Sprite") else {
        return FALLBACK;
    };
    let mut seen = vec![false; library.scripts.len()];
    let mut queue = vec![start];
    let mut count = 0usize;
    while let Some(index) = queue.pop() {
        if std::mem::replace(&mut seen[index], true) {
            continue;
        }
        count += def_lists[index].len();
        for dep in &deps[index] {
            if let Some(&next) = def_script.get(dep)
                && !seen[next]
            {
                queue.push(next);
            }
        }
    }
    count
}

pub(super) fn render_deps(deps: &[Vec<String>; 4]) -> Vec<(String, String)> {
    // `SwcDependencySet.depTypeMap` is a HashMap keyed by type code; the
    // JDK bucket walk of {"i","n","s","e"} yields s, e, i, n.
    let groups = [
        ("s", &deps[1]),
        ("e", &deps[3]),
        ("i", &deps[0]),
        ("n", &deps[2]),
    ];
    let mut out = Vec::new();
    for (kind, ids) in groups {
        for id in order::set_order(ids) {
            out.push((id, kind.to_string()));
        }
    }
    out
}

pub(super) fn catalog_scripts(units: &[Unit], visit: &[usize]) -> Vec<CatalogScript> {
    visit
        .iter()
        .map(|&index| {
            let unit = &units[index];
            CatalogScript {
                name: unit.script_name.clone(),
                modtime: unit.modtime,
                signature_checksum: unit.checksum,
                defs: unit.defs.clone(),
                deps: unit
                    .catalog_deps
                    .clone()
                    .unwrap_or_else(|| render_deps(&unit.deps)),
            }
        })
        .collect()
}

pub(super) fn catalog_components(roots: &Roots) -> Vec<CatalogComponent> {
    roots
        .components
        .iter()
        .map(|c| CatalogComponent {
            class_name: c.class_name.clone(),
            name: Some(c.id.clone()),
            uri: Some(c.uri.clone()),
        })
        .collect()
}

#[expect(
    clippy::too_many_arguments,
    reason = "export tail needs the assembled catalog pieces; a request struct would only rename them"
)]
pub(super) fn write_output(
    args: &CompcInvocation,
    output: &str,
    sink: Option<&crate::compile_api::ArtifactSink>,
    scripts: &[CatalogScript],
    components: &[CatalogComponent],
    files: &[CatalogFile],
    metadata: &[String],
    script_payloads: &[(String, Vec<u8>)],
    root_class: &str,
    extras: &[ExtraFile],
    stdout: &mut dyn std::fmt::Write,
) -> Result<(), CompcError> {
    let output_error = |message: String| {
        CompcError::line(DiagnosticBlock::pathless_error(message).with_code(ReportedCode::Output))
    };
    if args.directory {
        let dir = Path::new(output);
        let swf = library_swf_with_payloads(script_payloads, root_class);
        if let Some(sink) = sink {
            // Typed in-memory emission: the whole directory
            // output (library.swf + catalog + extras) is captured
            // as artifacts and nothing touches disk; callers that
            // front a CLI materialize them (flex-cli does).
            let digest = compute_sha256_hex(&swf);
            let catalog = render(&CatalogInput {
                scripts,
                components,
                files,
                metadata,
                digest: &digest,
            });
            sink.record(
                dir.join("library.swf"),
                swf,
                crate::compile_api::ArtifactKind::LibrarySwf,
            );
            sink.record(
                dir.join("catalog.xml"),
                catalog.into_bytes(),
                crate::compile_api::ArtifactKind::CatalogXml,
            );
            for extra in extras {
                sink.record(
                    dir.join(&extra.name),
                    extra.bytes.clone(),
                    crate::compile_api::ArtifactKind::AuxiliaryFile,
                );
            }
            return Ok(());
        }
        std::fs::create_dir_all(dir)
            .map_err(|e| output_error(format!("cannot create '{output}': {e}")))?;
        let digest = compute_sha256_hex(&swf);
        let catalog = render(&CatalogInput {
            scripts,
            components,
            files,
            metadata,
            digest: &digest,
        });
        std::fs::write(dir.join("catalog.xml"), catalog)
            .map_err(|e| output_error(format!("cannot write catalog.xml: {e}")))?;
        std::fs::write(dir.join("library.swf"), swf)
            .map_err(|e| output_error(format!("cannot write library.swf: {e}")))?;
        for extra in extras {
            let path = dir.join(&extra.name);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&path, &extra.bytes)
                .map_err(|e| output_error(format!("cannot write {}: {e}", extra.name)))?;
        }
        return Ok(());
    }
    let extra_bytes: Vec<(String, Vec<u8>)> = extras
        .iter()
        .map(|e| (e.name.clone(), e.bytes.clone()))
        .collect();
    let archive = assemble_archive_with_payloads(
        scripts,
        components,
        files,
        metadata,
        script_payloads,
        root_class,
        &extra_bytes,
    );
    let len = archive.len();
    if let Some(sink) = sink {
        sink.record(
            PathBuf::from(output),
            archive,
            crate::compile_api::ArtifactKind::Swc,
        );
    } else {
        std::fs::write(output, &archive)
            .map_err(|e| output_error(format!("cannot write '{output}': {e}")))?;
        let len =
            std::fs::metadata(output).map_or(len, |m| usize::try_from(m.len()).unwrap_or(len));
        let shown = shown_output(output);
        let _ = writeln!(stdout, "{shown} ({len} bytes)");
        return Ok(());
    }
    let shown = shown_output(output);
    let _ = writeln!(stdout, "{shown} ({len} bytes)");
    Ok(())
}

/// Absolute display spelling of the output path (progress line).
fn shown_output(output: &str) -> String {
    std::env::current_dir().map_or_else(
        |_| output.to_string(),
        |cwd| {
            let path = Path::new(output);
            if path.is_absolute() {
                output.to_string()
            } else {
                cwd.join(path).to_string_lossy().into_owned()
            }
        },
    )
}

pub(super) fn write_placeholder(path: Option<&str>, body: &str) {
    if let Some(path) = path {
        let _ = std::fs::write(path, body);
    }
}
