// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 frame-script recovery for XFL export
//! (Java `getFrameScriptsFromPack`,
//! `XFLConverter.java:4077-4202`, plus its
//! `getPackMainClassId` helper at :3411-3428):
//! convert the pack main-class constructor, read
//! its `addFrameScript` registrations, convert
//! each frame method body (dropping
//! `__setTab_`/`__setAcc_` calls) and render it
//! through the landed MethodBody sourcegen.
//! Split from `script.rs` (AS1/2 seam) for the
//! 400-line layout gate.

use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::abc::types::traits::trait_convert::script_pack::{
    ScriptPack, find_body_rc, is_package_kind, script_packs, simple_kind,
};
use crate::flash::helpers::graph_text_writer::TRAIT_INSTANCE_INITIALIZER;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::context::Converter;

/// ABC index over the SWF's decoded ABC tags
/// (Java `AbcIndexing(SWF, parent)` construction;
/// the port indexing takes the ABCs directly).
#[must_use]
pub fn abc_indexing(swf: &Swf) -> AbcIndexing {
    let abcs: Vec<Rc<abc::structured::Abc>> = swf
        .tags
        .iter()
        .filter_map(|tag| match tag {
            ResolvedTag::DoAbc(tag) => tag.abc.clone().map(Rc::new),
            ResolvedTag::DoAbc2(tag) => tag.abc.clone().map(Rc::new),
            _ => None,
        })
        .collect();
    AbcIndexing::with_abcs(None, &abcs)
}

thread_local! {
    /// Per-thread ABC index cache keyed by SWF content hash
    /// (built once per thread per SWF; content-identical
    /// across threads — same construction as the former
    /// per-converter lazy field). Thread-local because
    /// `AbcIndexing` is `Rc`-based and the converter must
    /// stay `Send` for the parallel symbol pool.
    static ABC_INDEX_CACHE: std::cell::RefCell<
        Option<(String, std::rc::Rc<AbcIndexing>)>,
    > = const { std::cell::RefCell::new(None) };
}

/// Cached ABC index for `swf` (see `ABC_INDEX_CACHE`).
fn abc_indexing_cached(swf: &Swf) -> std::rc::Rc<AbcIndexing> {
    ABC_INDEX_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((hash, indexing)) = slot.as_ref()
            && *hash == swf.hash_sha256
        {
            return indexing.clone();
        }
        let indexing = std::rc::Rc::new(abc_indexing(swf));
        *slot = Some((swf.hash_sha256.clone(), indexing.clone()));
        indexing
    })
}

/// Script class name for a timeline (Java
/// document-class / sprite-class pack lookup,
/// XFLConverter.java:4872, :6143): the document
/// class from the `SymbolClass` id-0 binding for
/// the main timeline, else the single linked
/// class of the sprite character.
#[must_use]
pub fn script_class_name(
    swf: &Swf,
    classes: &BTreeMap<i32, String>,
    character_id: i32,
    is_document: bool,
) -> Option<String> {
    if !is_document {
        return classes.get(&character_id).cloned();
    }
    swf.tags.iter().find_map(|tag| match tag {
        ResolvedTag::SymbolClass(sc) => sc
            .tags
            .iter()
            .zip(&sc.names)
            .find(|(id, _)| **id == 0)
            .map(|(_, name)| name.clone()),
        _ => None,
    })
}

/// Main class index of a pack (Java
/// `getPackMainClassId`, XFLConverter.java:3411-3428:
/// first public-package `TraitClass` in the pack).
fn pack_main_class_id(pack: &ScriptPack) -> Option<i32> {
    let abc = &pack.abc;
    let script = abc
        .scripts
        .get(usize::try_from(pack.script_index).unwrap_or(usize::MAX))?;
    let pool = Avm2ConstantPool::new(abc.clone());
    for idx in &pack.trait_indices {
        let Some(trait_) = script.traits.get(*idx) else {
            continue;
        };
        if trait_.tag() == 4 && is_package_kind(simple_kind(&pool, trait_)) {
            return i32::try_from(trait_.type_or_target).ok();
        }
    }
    None
}

/// Pack + main class index for a qualified class
/// name (Java `SWF.getScriptPacksByClassNames`
/// matching on pack package/script path).
fn find_pack(indexing: &AbcIndexing, class_name: &str) -> Option<(ScriptPack, i32)> {
    for abc in indexing.abcs() {
        for script_idx in 0..abc.scripts.len() {
            for pack in script_packs(abc, i32::try_from(script_idx).unwrap_or(0), None) {
                let qualified = if pack.package_name.is_empty() {
                    pack.script_name.clone()
                } else {
                    format!("{}.{}", pack.package_name, pack.script_name)
                };
                if qualified == class_name
                    && let Some(class_index) = pack_main_class_id(&pack)
                {
                    return Some((pack, class_index));
                }
            }
        }
    }
    None
}

/// `addFrameScript(frame, this.trait)` calls in a
/// converted constructor (Java
/// `getFrameScriptsFromPack` scan,
/// XFLConverter.java:4103-4148): frame index ->
/// method trait name pairs in item order.
fn add_frame_script_calls(
    items: &[Box<dyn crate::graph::graph_target_item::GraphTargetItem>],
    pool: &Avm2ConstantPool,
) -> Vec<(i32, String)> {
    let mut out = Vec::new();
    for item in items {
        let Some(call) = item.as_any().downcast_ref::<CallPropertyAvm2Item>() else {
            continue;
        };
        let Some(name_item) = call
            .property_name
            .as_any()
            .downcast_ref::<FullMultinameAvm2Item>()
        else {
            continue;
        };
        if name_item.resolved_multiname_name.as_deref() != Some("addFrameScript") {
            continue;
        }
        let mut i = 0_usize;
        while i + 1 < call.arguments.len() {
            if let Some(int_item) = call.arguments[i]
                .as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
            {
                let frame = int_item.value;
                let arg = &call.arguments[i + 1];
                let trait_name = if let Some(lex) = arg.as_any().downcast_ref::<GetLexAvm2Item>() {
                    Some(pool.multiname_get_name(
                        lex.multiname_index,
                        &HashSet::new(),
                        &[],
                        false,
                        true,
                    ))
                } else if let Some(get) = arg.as_any().downcast_ref::<GetPropertyAvm2Item>()
                    && get.object.as_any().downcast_ref::<ThisAvm2Item>().is_some()
                {
                    get.property_name
                        .as_any()
                        .downcast_ref::<FullMultinameAvm2Item>()
                        .map(|fm| {
                            pool.multiname_get_name(
                                fm.multiname_index,
                                &HashSet::new(),
                                &[],
                                false,
                                true,
                            )
                        })
                } else {
                    None
                };
                if let Some(trait_name) = trait_name {
                    out.push((frame, trait_name));
                }
            }
            i += 2;
        }
    }
    out
}

/// Whether an item is a `__setTab_*`/`__setAcc_*`
/// call removed from frame scripts upstream
/// (XFLConverter.java:4163-4178).
pub(super) fn is_set_tab_call(item: &dyn crate::graph::graph_target_item::GraphTargetItem) -> bool {
    let Some(call) = item.as_any().downcast_ref::<CallPropertyAvm2Item>() else {
        return false;
    };
    let Some(name_item) = call
        .property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
    else {
        return false;
    };
    name_item
        .resolved_multiname_name
        .as_deref()
        .is_some_and(|name| name.starts_with("__setTab_") || name.starts_with("__setAcc_"))
}

/// AS3 frame scripts by absolute frame index
/// (Java `getFrameScriptsFromPack`,
/// `XFLConverter.java:4077-4202`): convert the
/// pack main-class constructor, read its
/// `addFrameScript` registrations, convert each
/// frame method body (dropping
/// `__setTab_`/`__setAcc_` calls) and render it.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "Java getFrameScriptsFromPack kept sequential (XFLConverter.java:4077-4202)"
)]
pub fn frame_scripts_from_pack(
    indexing: &AbcIndexing,
    version: i32,
    class_name: &str,
    threads: usize,
    heuristic_local_names: bool,
    deobfuscation_level: Option<crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel>,
) -> BTreeMap<i32, String> {
    let mut ret: BTreeMap<i32, String> = BTreeMap::new();
    let Some((pack, class_index)) = find_pack(indexing, class_name) else {
        return ret;
    };
    let abc = &pack.abc;
    let Some(instance) = abc
        .instances
        .get(usize::try_from(class_index).unwrap_or(usize::MAX))
    else {
        return ret;
    };
    let Some(ctor_body) = find_body_rc(abc, instance.init_method) else {
        return ret;
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut ctor_convert_data = ConvertData::new();
    ctor_convert_data.heuristic_local_names = heuristic_local_names;
    ctor_convert_data.deobfuscation_mode = deobfuscation_level.map_or(0, |level| level.level());
    let ctor_items = convert_method_body_items(
        abc,
        indexing,
        &ctor_body,
        version,
        pack.script_index,
        class_index,
        &mut ctor_convert_data,
        vec![ctor_body.clone()],
        "??",
        &[],
        false,
        TRAIT_INSTANCE_INITIALIZER,
        Some(Vec::new()),
        &mut HashSet::new(),
        &HashSet::new(),
    );
    let frame_traits = add_frame_script_calls(&ctor_items, &pool);
    if frame_traits.is_empty() {
        return ret;
    }
    // Method/getter/setter traits by name (Java
    // multinameToMethodTrait map, :4150-4159).
    let mut by_name: BTreeMap<String, u32> = BTreeMap::new();
    for trait_ in &instance.traits {
        if matches!(trait_.tag(), 1..=3) {
            let name = pool.multiname_get_name(
                i32::try_from(trait_.name).unwrap_or(0),
                &HashSet::new(),
                &[],
                false,
                true,
            );
            by_name.insert(name, trait_.method_info());
        }
    }
    // Resolve jobs serially (trait-name lookup
    // order preserved), then render parallel
    // when more than one body is present.
    let mut jobs: Vec<super::script_as3_par::FrameBodyJob> = Vec::new();
    for (frame, trait_name) in &frame_traits {
        let Some(method_idx) = by_name.get(trait_name) else {
            continue;
        };
        if find_body_rc(abc, *method_idx).is_some() {
            jobs.push(super::script_as3_par::FrameBodyJob {
                frame: *frame,
                method_index: *method_idx,
            });
        }
    }
    // Always pool-executed (`threads` workers,
    // 0 = pool default sizing, 1 = pool of one;
    // user direction 2026-12-18) — no sequential
    // path for any size.
    let index_abcs: Vec<Rc<abc::structured::Abc>> = indexing.abcs().to_vec();
    let rendered = super::script_as3_par::render_frame_bodies_parallel(
        &jobs,
        &index_abcs,
        abc.as_ref(),
        version,
        pack.script_index,
        class_index,
        threads,
        heuristic_local_names,
        deobfuscation_level,
    );
    for (job, text) in jobs.iter().zip(rendered) {
        if let Some(text) = text {
            ret.insert(job.frame, text);
        }
    }
    ret
}

/// Merge AS3 frame scripts into a scene's
/// per-frame script map (Java merge at
/// `XFLConverter.java:4228-4231`): pack of the
/// timeline's script class, keyed by absolute
/// frame index; indexing built once and cached
/// on the converter.
pub(super) fn merge_as3_frame_scripts(
    converter: &mut Converter<'_>,
    sprite_id: i32,
    is_main: bool,
    scene_range: (usize, usize),
    version: i32,
    per_frame: &mut BTreeMap<usize, String>,
) {
    if !converter.is_as3 {
        return;
    }
    let Some(class_name) = script_class_name(converter.swf, &converter.classes, sprite_id, is_main)
    else {
        return;
    };
    let indexing = abc_indexing_cached(converter.swf);
    let threads = if converter.settings.threads > 0 {
        converter.settings.threads
    } else {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    };
    for (frame_index, script) in frame_scripts_from_pack(
        &indexing,
        version,
        &class_name,
        threads,
        converter.settings.heuristic_local_names,
        converter.settings.deobfuscation_level,
    ) {
        if let Ok(offset) = usize::try_from(frame_index)
            && (scene_range.0..=scene_range.1).contains(&offset)
        {
            per_frame.entry(offset).or_default().push_str(&script);
        }
    }
}
