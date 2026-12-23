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
//! 400-line layout limit.

use crate::xfl::converter::script_as3_par::RenderFrameBodiesParallelInputs;
use ffdec_avm2::abc::types::method_body::to_source::{
    ConvertMethodBodyItemsInputs, ConvertMethodBodyItemsOutputs,
};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use ffdec_avm2::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use ffdec_avm2::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use ffdec_avm2::abc::types::convert_data::ConvertData;
use ffdec_avm2::abc::types::method_body::convert_method_body_items;
use ffdec_avm2::abc::types::traits::trait_convert::TRAIT_INSTANCE_INITIALIZER;
use ffdec_avm2::abc::types::traits::trait_convert::hook_install::install_convert_hooks;
use ffdec_avm2::abc::types::traits::trait_convert::script_pack::{
    ScriptPack, find_body_rc, is_package_kind, script_packs, simple_kind,
};
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;

use super::context::Converter;
use crate::xfl::initializer_analysis::instance_name;
use ffdec_avm2::abc::avm2::deobfuscation::DeobfuscationLevel;
use ffdec_graph::ir::query::call_parts;

/// ABC index over the SWF's decoded ABC tags
/// (Java `AbcIndexing(SWF, parent)` construction;
/// the port indexing takes the ABCs directly).
#[must_use]
pub fn abc_indexing(swf: &Swf) -> AbcIndexing {
    let abcs: Vec<Rc<ash_abc_core::structured::Abc>> = swf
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
        Option<(String, Rc<AbcIndexing>)>,
    > = const { std::cell::RefCell::new(None) };
}

/// Cached ABC index for `swf` (see `ABC_INDEX_CACHE`).
fn abc_indexing_cached(swf: &Swf) -> Rc<AbcIndexing> {
    ABC_INDEX_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((hash, indexing)) = slot.as_ref()
            && *hash == swf.hash_sha256
        {
            return indexing.clone();
        }
        let indexing = Rc::new(abc_indexing(swf));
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
    items: &[ffdec_graph::ir::Stmt],
    _pool: &Avm2ConstantPool,
) -> Vec<(i32, String)> {
    let mut out = Vec::new();
    for item in items {
        let ffdec_graph::ir::Stmt::Expr(e) = item else {
            continue;
        };
        let Some((_receiver, call_name, arguments)) = call_parts(e) else {
            continue;
        };
        if call_name.as_deref() != Some("addFrameScript") {
            continue;
        }
        let mut i = 0_usize;
        while i + 1 < arguments.len() {
            if let ffdec_graph::ir::ExprKind::Lit(ffdec_graph::ir::Lit::Int(frame, _, _)) =
                &arguments[i].kind
            {
                let frame = *frame;
                let arg = &arguments[i + 1];
                let trait_name = match &arg.kind {
                    ffdec_graph::ir::ExprKind::GetLex { raw, .. } => Some(raw.to_string()),
                    ffdec_graph::ir::ExprKind::Member { .. } => instance_name(arg),
                    _ => None,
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
pub(super) fn is_set_tab_call(item: &ffdec_graph::ir::Stmt) -> bool {
    let ffdec_graph::ir::Stmt::Expr(e) = item else {
        return false;
    };
    let Some((_receiver, name, _arguments)) = call_parts(e) else {
        return false;
    };
    name.is_some_and(|name| name.starts_with("__setTab_") || name.starts_with("__setAcc_"))
}

/// AS3 frame scripts by absolute frame index
/// (Java `getFrameScriptsFromPack`,
/// `XFLConverter.java:4077-4202`): convert the
/// pack main-class constructor, read its
/// `addFrameScript` registrations, convert each
/// frame method body (dropping
/// `__setTab_`/`__setAcc_` calls) and render it.
#[must_use]
pub fn frame_scripts_from_pack(
    indexing: &AbcIndexing,
    version: i32,
    class_name: &str,
    threads: usize,
    heuristic_local_names: bool,
    deobfuscation_level: Option<DeobfuscationLevel>,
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
    install_convert_hooks(&mut ctor_convert_data);
    ctor_convert_data.heuristic_local_names = heuristic_local_names;
    ctor_convert_data.deobfuscation_mode = deobfuscation_level.map_or(0, |level| level.level());
    let ctor_items = convert_method_body_items(
        &[],
        false,
        TRAIT_INSTANCE_INITIALIZER,
        Some(instance.traits.clone()),
        &HashSet::new(),
        &ConvertMethodBodyItemsInputs {
            abc,
            abc_index: indexing,
            body: &ctor_body,
            swf_version: version,
            script_index: pack.script_index,
            class_index,
            call_stack: vec![ctor_body.clone()],
            path: "??",
        },
        &mut ConvertMethodBodyItemsOutputs {
            convert_data: &mut ctor_convert_data,
            seen_methods: &mut HashSet::new(),
        },
    );
    let frame_traits = add_frame_script_calls(&ctor_items.stmts, &pool);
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
    let index_abcs: Vec<Rc<ash_abc_core::structured::Abc>> = indexing.abcs().to_vec();
    let rendered = super::script_as3_par::render_frame_bodies_parallel(
        deobfuscation_level,
        &RenderFrameBodiesParallelInputs {
            jobs: &jobs,
            index_abcs: &index_abcs,
            pack_abc: abc.as_ref(),
            version,
            script_index: pack.script_index,
            class_index,
            threads,
            heuristic_local_names,
        },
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
