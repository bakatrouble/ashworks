// SPDX-License-Identifier: LGPL-3.0-or-later
//! Export job assembly split from the exporter
//! main module (perf insert):
//! pass 1 (sequential task/file-name assembly in
//! Java task order) plus the parallel width helper.
//! Pack rendering itself is the script_pack batch
//! seam; this module only decides job order.

use std::collections::HashSet;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::ScriptPack;
use crate::flash::abc::types::traits::trait_convert::script_pack::ScriptPackExt;
use crate::flash::exporters::exported_file::ExportedFile;
use crate::flash::exporters::settings::script_export_settings::ScriptExportSettings;
use crate::flash::swf::Swf;

use super::IGNORE_CLIKE_PACKAGES;
use super::mxml;

/// One ordered export job from pass 1 (mxml files
/// render inline in pass 3 assembly order; pack
/// renders defer to the parallel batch).
pub(crate) enum ExportJob {
    Mxml(ExportedFile),
    Render {
        render_pos: usize,
        pack_pos: usize,
        file_name: Option<String>,
    },
}

pub(crate) fn collect_export_jobs(
    packs: &[ScriptPack],
    flex_class: Option<&str>,
    ignored_classes: &[String],
    effective_settings: &ScriptExportSettings,
    indexing: &AbcIndexing,
    swf: &Swf,
) -> (Vec<ExportJob>, Vec<ScriptPack>) {
    let mut files: HashSet<String> = HashSet::new();
    // Pass 1 (sequential): task assembly in pack order
    // (Java AS3ScriptExporter.java:464-502): skip rules,
    // flex/MXML branch, and file-name assignment with
    // dedup. Rendering itself is pass 2.
    let mut jobs: Vec<ExportJob> = Vec::new();
    let mut render_packs: Vec<ScriptPack> = Vec::new();
    for (pack_pos, item) in packs.iter().enumerate() {
        if !item.is_simple && IGNORE_CLIKE_PACKAGES {
            continue;
        }
        let raw = item.class_path_raw();
        if ignored_classes.contains(&raw) {
            continue;
        }
        if flex_class == Some(raw.as_str()) {
            // Java :471-479: flex main class exports
            // as MXML instead of the pack source.
            let mxml = mxml::generate_mxml(
                swf.version,
                indexing,
                item,
                effective_settings
                    .deobfuscation_level
                    .map_or(0, |level| level.level()),
            );
            let file_name = item.export_file_name(".mxml", Some(swf));
            files.insert(file_name.to_lowercase());
            jobs.push(ExportJob::Mxml(ExportedFile {
                file_name,
                data: mxml.into_bytes(),
            }));
            continue;
        }

        let mut rel_file: Option<String> = None;
        if !effective_settings.single_file() {
            let mut file_path =
                item.export_file_name(effective_settings.file_extension(), Some(swf));
            if files.contains(&file_path.to_lowercase()) {
                file_path = super::embedded::dedup_file_name(&file_path, &files);
            }
            files.insert(file_path.to_lowercase());
            rel_file = Some(file_path);
        }

        jobs.push(ExportJob::Render {
            render_pos: render_packs.len(),
            pack_pos,
            file_name: rel_file,
        });
        render_packs.push(item.clone());
    }

    (jobs, render_packs)
}

/// Parallel pack-render width (Java
/// `Configuration.getParallelThreadCount`):
/// explicit `threads` setting wins, else
/// available parallelism all available cores.
pub(crate) fn pack_threads(settings: &ScriptExportSettings) -> usize {
    if settings.threads > 0 {
        return settings.threads;
    }
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}
