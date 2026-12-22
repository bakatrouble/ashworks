// SPDX-License-Identifier: LGPL-3.0-or-later
//! Prep/render phases of `export_action_script3` (split
//! for the layout limit).

use std::collections::{HashMap, HashSet};

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::{
    BatchPackOutcome, BatchPackSettings, to_source_packs_parallel_indexed,
};
use crate::flash::abc::types::traits::trait_convert::{ScriptPack, embed_lines_by_class};
use crate::flash::exporters::settings::script_export_settings::ScriptExportSettings;
use crate::flash::swf::Swf;
use crate::graph::dotted_chain::DottedChain;

/// Settings/include-classes prep bundle of
/// [`export_action_script3`].
pub(super) struct ExportPrep {
    pub(super) document_class: Option<String>,
    pub(super) effective_settings: ScriptExportSettings,
    pub(super) include_classes: String,
    pub(super) imports: String,
    pub(super) document_pkg: Option<String>,
    pub(super) embed_lines: HashMap<String, Vec<String>>,
}

/// Prep phase of [`export_action_script3`].
pub(super) fn export_script3_prep(
    swf: &Swf,
    packs: &[ScriptPack],
    indexing: &AbcIndexing,
    export_settings: &ScriptExportSettings,
) -> ExportPrep {
    let flex_class: Option<String> = None;
    let ignored_classes: Vec<String> = Vec::new();
    let document_class = swf.get_document_class();
    let mut effective_settings = export_settings.clone();

    let mut include_classes = String::new();
    let mut imports = String::new();
    let document_pkg = document_class.as_ref().map(|class| {
        DottedChain::parse_no_suffix(Some(class))
            .get_without_last()
            .to_printable_string(&mut HashSet::new(), Some(swf), true)
    });

    if document_class.is_some() {
        let scanned = super::embedded::scan_include_classes(
            swf,
            packs,
            flex_class.as_deref(),
            &ignored_classes,
        );
        imports = scanned.0;
        include_classes = scanned.1;
    }

    // Java :459-462: no sound/image/font classes ->
    // includeAllClasses off for this export.
    if include_classes.is_empty() {
        effective_settings.set_include_all_classes(false);
    }

    // Synthesized [Embed] header lines (Java
    // InstanceInfo.java:173-296 via TraitClass.java:257):
    // precomputed once for the pack renders below.
    let embed_lines = embed_lines_by_class(
        swf,
        indexing,
        effective_settings
            .assets_dir
            .as_deref()
            .unwrap_or("/_assets/"),
        effective_settings.export_embed_fla_mode(),
    );

    ExportPrep {
        document_class,
        effective_settings,
        include_classes,
        imports,
        document_pkg,
        embed_lines,
    }
}

/// Pass 2 of [`export_action_script3`]: batch settings
/// plus parallel pack renders.
pub(super) fn export_script3_render_outcomes(
    swf: &Swf,
    render_packs: &[ScriptPack],
    effective_settings: &ScriptExportSettings,
    document_class: Option<&String>,
    embed_lines: &HashMap<String, Vec<String>>,
) -> Vec<BatchPackOutcome> {
    let mut batch_settings = BatchPackSettings::default();
    batch_settings
        .assets_dir
        .clone_from(&effective_settings.assets_dir);
    batch_settings.document_class = document_class.cloned();
    batch_settings.embed_lines.clone_from(embed_lines);
    batch_settings.deobfuscation_level = effective_settings.deobfuscation_level;
    batch_settings.set_ignore_frame_scripts(effective_settings.ignore_frame_scripts());
    batch_settings.set_ignore_accessibility(effective_settings.ignore_accessibility());
    batch_settings.set_export_embed(effective_settings.export_embed());
    batch_settings.set_export_embed_fla_mode(effective_settings.export_embed_fla_mode());
    batch_settings.set_include_all_classes(effective_settings.include_all_classes());
    batch_settings.set_heuristic_local_names(effective_settings.heuristic_local_names());
    // Indexed entry: SWF-wide index (same
    // construction as `indexing` above).
    let index_abcs = swf.abc_list();
    to_source_packs_parallel_indexed(
        render_packs,
        swf.version,
        super::jobs::pack_threads(effective_settings),
        &batch_settings,
        &index_abcs,
    )
}
