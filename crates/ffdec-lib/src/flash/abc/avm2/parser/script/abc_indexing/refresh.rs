// SPDX-License-Identifier: LGPL-3.0-or-later
//! Refresh/removal side of `AbcIndexing`
//! (Java `refreshSelected`/`refreshAbc`/
//! `removeAbc`/`selectAbc`,
//! AbcIndexing.java:1194-1327).
//!
//! Documented deviations (position-based port):
//! Java keys entries by ABC object identity, so
//! removal leaves ambiguous entries and parent
//! links pointing at the removed ABC; the port
//! drops ambiguous records and parent links into
//! the removed position and decrements higher
//! positions. The selected-ABC slot clears on
//! removal (Java keeps the dangling reference).
//! `removeAbc` alone does not rebuild the
//! package map (Java rebuilds only in
//! `refreshAbc`/`selectAbc`).

use std::collections::HashMap;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use super::AbcIndexing;
use super::types::{PropertyDef, PropertyNsDef, TraitIndexRec};

/// Remaps a position after removal at `removed`
/// (`None` = the removed ABC itself).
fn remap_pos(pos: usize, removed: usize) -> Option<usize> {
    match pos.cmp(&removed) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(pos - 1),
        std::cmp::Ordering::Less => Some(pos),
    }
}

/// Rebuilds one `PropertyDef` map after a removal.
fn rebuild_property_map(target: &mut HashMap<PropertyDef, TraitIndexRec>, removed: usize) {
    let old = std::mem::take(target);
    for (mut key, mut rec) in old {
        let Some(new_pos) = remap_pos(rec.abc_pos, removed) else {
            continue;
        };
        if let Some(key_pos) = key.abc_pos {
            key.abc_pos = remap_pos(key_pos, removed);
        }
        rec.abc_pos = new_pos;
        target.insert(key, rec);
    }
}

/// Rebuilds one `PropertyNsDef` map after a removal.
fn rebuild_ns_map(target: &mut HashMap<PropertyNsDef, TraitIndexRec>, removed: usize) {
    let old = std::mem::take(target);
    for (mut key, mut rec) in old {
        let Some(new_pos) = remap_pos(rec.abc_pos, removed) else {
            continue;
        };
        if let Some(key_pos) = key.abc_pos {
            key.abc_pos = remap_pos(key_pos, removed);
        }
        rec.abc_pos = new_pos;
        target.insert(key, rec);
    }
}

/// Rebuilds one ambiguous map after a removal
/// (module doc deviation: records for the removed
/// ABC are dropped, the rest remapped).
fn rebuild_ambiguous(target: &mut HashMap<(String, String), Vec<TraitIndexRec>>, removed: usize) {
    let old = std::mem::take(target);
    for (key, records) in old {
        let kept: Vec<TraitIndexRec> = records
            .into_iter()
            .filter_map(|mut rec| {
                let new_pos = remap_pos(rec.abc_pos, removed)?;
                rec.abc_pos = new_pos;
                Some(rec)
            })
            .collect();
        if !kept.is_empty() {
            target.insert(key, kept);
        }
    }
}

impl AbcIndexing {
    /// Removes an ABC from the index (Java
    /// `removeAbc`): the ABC list entry, class
    /// entries, and the property/NS property
    /// maps lose their entries for that ABC.
    pub fn remove_abc(&mut self, abc: &Rc<Abc>) {
        let Some(pos) = self.abc_pos_of(abc) else {
            return;
        };
        self.abcs.remove(pos);

        // Classes.
        let old_classes = std::mem::take(&mut self.classes);
        for (mut key, mut rec) in old_classes {
            let Some(new_pos) = remap_pos(rec.abc_pos, pos) else {
                continue;
            };
            key.abc_pos = new_pos;
            rec.abc_pos = new_pos;
            rec.parent = rec.parent.and_then(|(parent_pos, parent_index)| {
                remap_pos(parent_pos, pos).map(|parent_pos| (parent_pos, parent_index))
            });
            self.classes.insert(key, rec);
        }

        rebuild_property_map(&mut self.instance_properties, pos);
        rebuild_property_map(&mut self.class_properties, pos);
        rebuild_ns_map(&mut self.script_properties, pos);
        rebuild_ns_map(&mut self.class_ns_properties, pos);
        rebuild_ns_map(&mut self.instance_ns_properties, pos);
        rebuild_ambiguous(&mut self.instance_ambiguous, pos);
        rebuild_ambiguous(&mut self.class_ambiguous, pos);
        rebuild_ambiguous(&mut self.script_ambiguous, pos);

        // Selected slot (module doc deviation).
        self.selected_pos = self
            .selected_pos
            .and_then(|selected| remap_pos(selected, pos));
    }

    /// Refreshes an ABC in the index (Java
    /// `refreshAbc`: remove, re-add, rebuild the
    /// package map).
    pub fn refresh_abc(&mut self, abc: &Rc<Abc>) {
        self.remove_abc(abc);
        self.add_abc(abc.clone());
        self.rebuild_pkg_to_objects_name_map();
    }

    /// Refreshes the selected ABC (Java
    /// `refreshSelected`).
    pub fn refresh_selected(&mut self) {
        if let Some(abc) = self.get_selected_abc_rc() {
            self.refresh_abc(&abc);
        }
    }

    /// Selects an ABC for indexing (Java
    /// `selectAbc`): selects when already indexed,
    /// otherwise adds it and rebuilds the package map.
    pub fn select_abc(&mut self, abc: Rc<Abc>) {
        if let Some(pos) = self.abc_pos_of(&abc) {
            self.selected_pos = Some(pos);
        } else {
            self.add_abc(abc);
            self.rebuild_pkg_to_objects_name_map();
        }
    }
}
