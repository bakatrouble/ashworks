// SPDX-License-Identifier: LGPL-3.0-or-later
//! Character-usage analysis for XFL export
//! (Java `XFLConverter` shape-usage walks:
//! non-library shapes, small shapes, placed
//! characters, multi-usage morph shapes).

use std::collections::{BTreeMap, HashSet};

use flex_xfl::RawAttrs;
use indexmap::IndexSet;

use crate::flash::swf::Swf;
use crate::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::character::is_shape;
use super::context::Converter;
use super::context_morph_usages::{insert_placed, matrix_nonempty};

pub(super) fn collect_from_tag(tag: &ResolvedTag, converter: &mut Converter<'_>) {
    match tag {
        ResolvedTag::ExportAssets(ea) => {
            for (index, id) in ea.tags.iter().enumerate() {
                converter
                    .variables
                    .entry(*id)
                    .or_insert_with(|| ea.names.get(index).cloned().unwrap_or_default());
            }
        }
        ResolvedTag::ImportAssets(ia) => {
            converter.has_import = true;
            for (index, id) in ia.tags.iter().enumerate() {
                if let Some(name) = ia.names.get(index) {
                    converter.variables.insert(*id, name.clone());
                }
                if converter.has_character(*id) {
                    converter.import_urls.insert(*id, ia.url.clone());
                }
            }
        }
        ResolvedTag::ImportAssets2(ia) => {
            converter.has_import = true;
            for (index, id) in ia.tags.iter().enumerate() {
                if let Some(name) = ia.names.get(index) {
                    converter.variables.insert(*id, name.clone());
                }
                if converter.has_character(*id) {
                    converter.import_urls.insert(*id, ia.url.clone());
                }
            }
        }
        _ => {}
    }
}

/// Shapes used effectively once and without
/// multi-layer records (Java
/// `getNonLibraryShapes`,
/// `XFLConverter.java:1388-1410` +
/// `walkShapeUsages` :1260-1332 +
/// `shapeHasMultiLayers` :881-891).
#[must_use]
pub fn non_library_shapes(swf: &Swf) -> IndexSet<i32> {
    let mut usages: BTreeMap<i32, i64> = BTreeMap::new();
    walk_shape_usages(&swf.tags, &mut usages);
    let mut ret = IndexSet::new();
    for (id, count) in usages {
        if count < 2
            && let Some(tag) = swf.get_character(id)
            && is_shape(tag)
            && !shape_has_multi_layers(tag)
        {
            ret.insert(id);
        }
    }
    ret
}

fn shape_has_multi_layers(tag: &ResolvedTag) -> bool {
    let records = shape_records_of(tag);
    records.iter().any(|record| {
        matches!(record, crate::flash::types::shaperecords::shape_record::ShapeRecord::StyleChange(scr) if scr.state_new_styles)
    })
}

/// Shape records of a shape tag (Java
/// `ShapeTag.getShapes().shapeRecords`).
#[must_use]
pub fn shape_records_of(
    tag: &ResolvedTag,
) -> Vec<crate::flash::types::shaperecords::shape_record::ShapeRecord> {
    match tag {
        ResolvedTag::DefineShape(t) => t.shapes.shape_records.clone(),
        ResolvedTag::DefineShape2(t) => t.shapes.shape_records.clone(),
        ResolvedTag::DefineShape3(t) => t.shapes.shape_records.clone(),
        ResolvedTag::DefineShape4(t) => t.shapes.shape_records.clone(),
        _ => Vec::new(),
    }
}

fn walk_shape_usages(tags: &[ResolvedTag], usages: &mut BTreeMap<i32, i64>) {
    let mut depth_map: BTreeMap<i32, i32> = BTreeMap::new();
    let mut depth_name: BTreeMap<i32, bool> = BTreeMap::new();
    let mut depth_color: BTreeMap<i32, bool> = BTreeMap::new();
    let mut depth_cache: BTreeMap<i32, bool> = BTreeMap::new();
    let mut depth_matrix: BTreeMap<i32, bool> = BTreeMap::new();
    for tag in tags {
        match tag {
            ResolvedTag::DefineSprite(sprite) => {
                walk_shape_usages(&sprite.sub_tags, usages);
            }
            ResolvedTag::RemoveObject(rem) => {
                clear_depth(
                    rem.depth,
                    &mut depth_map,
                    &mut depth_name,
                    &mut depth_color,
                    &mut depth_cache,
                    &mut depth_matrix,
                );
            }
            ResolvedTag::RemoveObject2(rem) => {
                clear_depth(
                    rem.depth,
                    &mut depth_map,
                    &mut depth_name,
                    &mut depth_color,
                    &mut depth_cache,
                    &mut depth_matrix,
                );
            }
            ResolvedTag::PlaceObject(_)
            | ResolvedTag::PlaceObject2(_)
            | ResolvedTag::PlaceObject3(_)
            | ResolvedTag::PlaceObject4(_) => {
                if let Some(args) = place_usage_args(tag) {
                    usage_place(
                        args.0,
                        args.1,
                        args.2,
                        args.3,
                        args.4,
                        args.5,
                        args.6,
                        &mut depth_map,
                        &mut depth_name,
                        &mut depth_color,
                        &mut depth_cache,
                        &mut depth_matrix,
                        usages,
                    );
                }
            }
            _ => {}
        }
    }
}

#[allow(
    clippy::type_complexity,
    reason = "place-flag tuple mirrors the Java PlaceObjectTypeTag accessors"
)]
fn place_usage_args(tag: &ResolvedTag) -> Option<(i32, bool, bool, bool, bool, bool, i32)> {
    match tag {
        ResolvedTag::PlaceObject(po) => Some((
            po.depth,
            false,
            false,
            po.color_transform.is_some(),
            false,
            matrix_nonempty(&po.matrix),
            po.character_id,
        )),
        ResolvedTag::PlaceObject2(po) => Some((
            po.depth,
            po.place_flag_move,
            po.place_flag_has_name,
            po.place_flag_has_color_transform,
            po.cache_as_bitmap(),
            po.place_flag_has_matrix,
            if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
        )),
        ResolvedTag::PlaceObject3(po) => Some((
            po.depth,
            po.place_flag_move,
            po.place_flag_has_name,
            po.place_flag_has_color_transform,
            false,
            po.matrix.is_some(),
            if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
        )),
        ResolvedTag::PlaceObject4(po) => Some((
            po.depth,
            po.place_flag_move,
            po.place_flag_has_name,
            po.place_flag_has_color_transform,
            po.bitmap_cache == 1,
            po.matrix.is_some(),
            if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
        )),
        _ => None,
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the Java walkShapeUsages depth maps"
)]
fn clear_depth(
    depth: i32,
    depth_map: &mut BTreeMap<i32, i32>,
    depth_name: &mut BTreeMap<i32, bool>,
    depth_color: &mut BTreeMap<i32, bool>,
    depth_cache: &mut BTreeMap<i32, bool>,
    depth_matrix: &mut BTreeMap<i32, bool>,
) {
    depth_map.remove(&depth);
    depth_name.remove(&depth);
    depth_color.remove(&depth);
    depth_cache.remove(&depth);
    depth_matrix.remove(&depth);
}

#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "mirrors the Java walkShapeUsages place handling"
)]
fn usage_place(
    depth: i32,
    flag_move: bool,
    has_name: bool,
    has_color: bool,
    cache_bitmap: bool,
    has_matrix: bool,
    character_id: i32,
    depth_map: &mut BTreeMap<i32, i32>,
    depth_name: &mut BTreeMap<i32, bool>,
    depth_color: &mut BTreeMap<i32, bool>,
    depth_cache: &mut BTreeMap<i32, bool>,
    depth_matrix: &mut BTreeMap<i32, bool>,
    usages: &mut BTreeMap<i32, i64>,
) {
    if flag_move == depth_map.contains_key(&depth) {
        if !flag_move {
            depth_name.insert(depth, false);
            depth_color.insert(depth, false);
            depth_cache.insert(depth, false);
            depth_matrix.insert(depth, false);
        }
        if has_name {
            depth_name.insert(depth, true);
        } else if has_color {
            depth_color.insert(depth, true);
        } else if cache_bitmap {
            depth_cache.insert(depth, true);
        } else if has_matrix {
            depth_matrix.insert(depth, true);
        }
        let mut ch = character_id;
        if ch == -1 {
            if let Some(known) = depth_map.get(&depth) {
                ch = *known;
            }
        } else {
            depth_map.insert(depth, ch);
        }
        if ch == -1 {
            return;
        }
        let count = usages.entry(ch).or_insert(0);
        *count += 1;
        // Java else-if chain: at most one bonus.
        if depth_name.get(&depth).copied().unwrap_or(false)
            || depth_color.get(&depth).copied().unwrap_or(false)
            || depth_cache.get(&depth).copied().unwrap_or(false)
            || depth_matrix.get(&depth).copied().unwrap_or(false)
        {
            *count += 1;
        }
    }
}

/// Small shapes (Java `getSmallShapes` +
/// `isShapeSmall`, `XFLConverter.java:917-943,1412-1425`:
/// bounds width and height both < 1000 twips).
#[must_use]
pub fn small_shapes(swf: &Swf) -> HashSet<i32> {
    let mut ret = HashSet::new();
    for id in swf.character_ids() {
        if let Some(tag) = swf.get_character(id)
            && is_shape(tag)
        {
            let (w, h) = shape_bounds_wh(tag);
            if w < 1000.0 && h < 1000.0 {
                ret.insert(id);
            }
        }
    }
    ret
}

fn shape_bounds_wh(tag: &ResolvedTag) -> (f64, f64) {
    let rect = match tag {
        ResolvedTag::DefineShape(t) => &t.shape_bounds,
        ResolvedTag::DefineShape2(t) => &t.shape_bounds,
        ResolvedTag::DefineShape3(t) => &t.shape_bounds,
        ResolvedTag::DefineShape4(t) => &t.shape_bounds,
        _ => return (0.0, 0.0),
    };
    (
        f64::from(rect.x_max - rect.x_min),
        f64::from(rect.y_max - rect.y_min),
    )
}

/// Placed character ids (Java
/// `collectPlacedCharacters`,
/// `XFLConverter.java:1961-1976`).
#[must_use]
pub fn collect_placed_characters(tags: &[ResolvedTag]) -> HashSet<i32> {
    let mut ret = HashSet::new();
    for tag in tags {
        match tag {
            ResolvedTag::DefineSprite(sprite) => {
                ret.extend(collect_placed_characters(&sprite.sub_tags));
            }
            ResolvedTag::PlaceObject(po) => {
                ret.insert(po.character_id);
            }
            ResolvedTag::PlaceObject2(po) => {
                insert_placed(&mut ret, po.place_flag_has_character, po.character_id);
            }
            ResolvedTag::PlaceObject3(po) => {
                insert_placed(&mut ret, po.place_flag_has_character, po.character_id);
            }
            ResolvedTag::PlaceObject4(po) => {
                insert_placed(&mut ret, po.place_flag_has_character, po.character_id);
            }
            _ => {}
        }
    }
    ret
}

pub use super::context_morph_usages::{multi_usage_morph_shapes, tag_character_id};

impl Converter<'_> {
    /// Linkage attributes for a character
    /// (Java `writeLinkage`,
    /// `XFLConverter.java:2751-2773`).
    #[must_use]
    pub fn linkage_attrs(&self, id: i32) -> RawAttrs {
        let mut attrs = RawAttrs::new();
        let mut export_for_as = false;
        if let Some(class) = self.classes.get(&id) {
            export_for_as = true;
            attrs.insert("linkageClassName".to_string(), class.clone());
        }
        if let Some(variable) = self.variables.get(&id) {
            export_for_as = true;
            attrs.insert("linkageIdentifier".to_string(), variable.clone());
        }
        if let Some(url) = self.import_urls.get(&id) {
            attrs.insert("linkageImportForRS".to_string(), "true".to_string());
            attrs.insert("linkageURL".to_string(), url.clone());
            export_for_as = false;
        }
        if export_for_as {
            if !self.exported_first_frame.contains(&id) {
                attrs.insert("linkageExportInFirstFrame".to_string(), "false".to_string());
            }
            attrs.insert("linkageExportForAS".to_string(), "true".to_string());
        }
        attrs
    }
}
