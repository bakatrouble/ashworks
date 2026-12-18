// SPDX-License-Identifier: LGPL-3.0-or-later
//! Worker snapshot/clone support for the parallel
//! symbol-conversion pool (FLEX-261 slice A); split
//! from `context` for the layout gate.

use std::collections::BTreeMap;

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::character_library_names::{
    LibraryCharKind, collect_requested_names, initialize_names,
};
use crate::flash::xfl::morph_shape_symbols::MorphShapeSymbols;

use super::character::library_kind;
use super::context::Converter;
use super::context_usages;

impl<'a> Converter<'a> {
    /// Worker snapshot for the parallel `convert_symbols`
    /// pool (FLEX-261 slice A): clones the read-mostly lookup
    /// state; `files`/`dat_files` keep names only (symbol
    /// conversion reads names, never payload bytes — media
    /// payloads are produced by the earlier sequential media
    /// phase). Sentinel counters start armed; the caller
    /// resets them per symbol via [`Self::reset_worker_counters`].
    #[must_use]
    pub fn worker_clone(&self) -> Converter<'a> {
        Converter {
            swf: self.swf,
            settings: self.settings,
            fla_version: self.fla_version,
            names: self.names.clone(),
            imported_counter: self.imported_counter,
            item_counter: self.item_counter,
            files: self
                .files
                .iter()
                .map(|(name, _)| (name.clone(), Vec::new()))
                .collect(),
            dat_files: self
                .dat_files
                .iter()
                .map(|(name, _)| (name.clone(), Vec::new()))
                .collect(),
            exported_first_frame: self.exported_first_frame.clone(),
            import_urls: self.import_urls.clone(),
            variables: self.variables.clone(),
            classes: self.classes.clone(),
            has_import: self.has_import,
            non_library_shapes: self.non_library_shapes.clone(),
            small_shapes: self.small_shapes.clone(),
            folders: self.folders.clone(),
            morph_multi_usage: self.morph_multi_usage.clone(),
            morph_symbols: self.morph_symbols.clone(),
            components: self.components.clone(),
            as2_components: self.as2_components.clone(),
            initializer_analysis: self.initializer_analysis.clone(),
            is_as3: self.is_as3,
            component_instance_counter: self.component_instance_counter,
            placed_characters: self.placed_characters.clone(),
            outline_seed: self.outline_seed,
            color_sentinel: Some(0),
            item_sentinel: Some(0),
            uid_sentinel: Some(0),
            imported_events: Vec::new(),
            names_inserted: Vec::new(),
            scene_pool: self.scene_pool.clone(),
            progress: self.progress.clone(),
        }
    }

    /// Reset per-symbol worker sentinel counters and the
    /// imported-encounter record (called by the worker loop
    /// before each symbol; the clone's names/side-effect
    /// buffers are discarded by the caller per symbol).
    pub fn reset_worker_counters(&mut self) {
        if let Some(seq) = &mut self.color_sentinel {
            *seq = 0;
        }
        if let Some(seq) = &mut self.item_sentinel {
            *seq = 0;
        }
        if let Some(seq) = &mut self.uid_sentinel {
            *seq = 0;
        }
        self.imported_events.clear();
    }

    pub(super) fn collect_characters(&mut self) {
        self.collect_linkage();
        // Non-library shapes + small shapes +
        // placed characters + morph usages.
        self.non_library_shapes = context_usages::non_library_shapes(self.swf);
        self.small_shapes = context_usages::small_shapes(self.swf);
        self.placed_characters = context_usages::collect_placed_characters(&self.swf.tags);
        self.morph_multi_usage = context_usages::multi_usage_morph_shapes(&self.swf.tags);
        self.morph_symbols =
            MorphShapeSymbols::collect(self.swf, &self.swf.tags, &self.morph_multi_usage);
        self.collect_components();
        // Names (Java CharacterLibraryNames.initialize
        // + folders from the names).
        let requested = collect_requested_names(&self.swf.tags);
        let characters: Vec<(i32, LibraryCharKind)> = self
            .character_ids()
            .iter()
            .map(|id| {
                let kind = self
                    .swf
                    .get_character(*id)
                    .map_or(LibraryCharKind::Other, library_kind);
                (*id, kind)
            })
            .collect();
        let mut non_library = std::mem::take(&mut self.non_library_shapes);
        self.folders = initialize_names(&requested, &characters, &mut self.names, &mut non_library);
        self.non_library_shapes = non_library;
    }

    pub(super) fn collect_linkage(&mut self) {
        // Classes: inverse of the SWF class map
        // (Java getCharacterClasses: only when
        // exactly one class name, XFLConverter.java:5511-5521).
        let mut by_id: BTreeMap<i32, Vec<String>> = BTreeMap::new();
        for (class, id) in &self.swf.class_to_character_id {
            by_id.entry(*id).or_default().push(class.clone());
        }
        for (id, mut classes) in by_id {
            classes.sort();
            classes.dedup();
            if classes.len() == 1 {
                self.classes.insert(id, classes.remove(0));
            }
        }
        // Variables + imports + first-frame
        // exports (XFLConverter.java:6190-6260
        // and getCharacterVariables :5524-5547).
        let mut frame = 1;
        for tag in &self.swf.tags {
            context_usages::collect_from_tag(tag, self);
            if frame == 1 {
                match tag {
                    ResolvedTag::ExportAssets(ea) => {
                        for id in &ea.tags {
                            if self.has_character(*id) {
                                self.exported_first_frame.insert(*id);
                            }
                        }
                    }
                    ResolvedTag::SymbolClass(sc) => {
                        for id in &sc.tags {
                            if *id != 0 && self.has_character(*id) {
                                self.exported_first_frame.insert(*id);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if matches!(tag, ResolvedTag::ShowFrame(_)) {
                frame += 1;
            }
        }
        // Class source URLs (Java
        // getClassSourceUrl loop): the port SWF
        // has no class source-url index; skipped
        // (documented deviation).
    }
}
