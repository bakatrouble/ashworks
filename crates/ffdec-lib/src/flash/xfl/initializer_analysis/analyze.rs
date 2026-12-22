// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-class AS3 initializer analysis (Java
//! `ComponentConverter.analyze`).
//!
//! Documented deviations: character identity ports
//! as character ids; `getCharacterByClass` misses
//! where Java dereferences (frame matching) read as
//! "not found" instead of Java NPE; frame-method
//! names from `GetLex` targets use the pool display
//! name (Java `getName` null only for malformed
//! multinames, unreachable here).

use std::collections::{BTreeMap, HashMap, HashSet};

use ash_abc_core::structured::Instance;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instructions::{CallPropVoid, CallProperty};
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_MULTINAME_INDEX;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::ScriptPack;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::builder::build_timeline;
use crate::flash::xfl::component_definition::ComponentDefinition;
use crate::ir::query;
use crate::ir::{Body, Dialect, ExprKind, ExprRef, Lit, Stmt};

use super::read_initializer::read_initializer;
use super::{
    Initializer, InitializerAnalysis, body_key, character_id_of, convert_method, instance_name,
    multiname_display_name, name_of_trait, qualified_name,
};
use crate::flash::abc::avm2::avm2_code::Avm2Code;

/// Caller-items accumulator preserving insertion
/// order (Java `LinkedHashMap<Integer, List>`).
type Callers = Vec<(i32, Body)>;

fn callers_entry(callers: &mut Callers, frame: i32) -> &mut Vec<Stmt> {
    if let Some(pos) = callers.iter().position(|(key, _)| *key == frame) {
        &mut callers[pos].1.stmts
    } else {
        callers.push((
            frame,
            Body {
                stmts: Vec::new(),
                dialect: Dialect::As3,
                temp_declarations: HashSet::new(),
            },
        ));
        let last = callers.len() - 1;
        &mut callers[last].1.stmts
    }
}

/// Call parts of a statement expression, if any.
fn stmt_call_parts(stmt: &Stmt) -> Option<(&ExprRef, Option<String>, &[ExprRef])> {
    match stmt {
        Stmt::Expr(e) => query::call_parts(e),
        _ => None,
    }
}

/// Per-class analysis (Java `analyze`).
pub(super) fn analyze(
    swf: &Swf,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    class_index: i32,
    definitions: &HashMap<String, std::sync::Arc<ComponentDefinition>>,
    result: &mut InitializerAnalysis,
    deobfuscation_mode: i32,
) {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    let Some(instance) = usize::try_from(class_index)
        .ok()
        .and_then(|index| pack.abc.instances.get(index))
    else {
        return;
    };
    let component_fields = analyze_component_fields(&pool, instance, definitions);
    if component_fields.is_empty() {
        return;
    }
    let owner = qualified_name(&pool, i32::try_from(instance.name).unwrap_or(i32::MAX));
    let Some((owner_tags, character_id)) = analyze_owner_tags(swf, &owner) else {
        return;
    };
    let mut methods: HashMap<String, Initializer> = HashMap::new();
    for trait_ in &instance.traits {
        if !(1..=3).contains(&trait_.tag()) {
            continue;
        }
        if let Some(initializer) = read_initializer(
            swf,
            abc_index,
            pack,
            class_index,
            trait_,
            &component_fields,
            deobfuscation_mode,
        ) {
            result.method_definitions.insert(
                body_key(&pack.abc, initializer.body.method),
                initializer.definition.clone(),
            );
            methods.insert(name_of_trait(&pool, trait_), initializer);
        } else {
            let method = name_of_trait(&pool, trait_);
            for (field_name, definition) in &component_fields {
                if method.starts_with(&format!("__setProp_{field_name}_")) {
                    result.blocked_classes.insert(definition.class_name.clone());
                }
            }
        }
    }
    if methods.is_empty() {
        return;
    }
    let Some((callers, supported_callers)) = analyze_callers(
        swf,
        abc_index,
        pack,
        class_index,
        deobfuscation_mode,
        &pool,
        instance,
    ) else {
        return;
    };
    let unsafe_methods =
        analyze_unsafe_methods(&pool, pack, &methods, &supported_callers, &callers);
    for method in &unsafe_methods {
        if let Some(initializer) = methods.get(method) {
            result
                .blocked_classes
                .insert(initializer.definition.class_name.clone());
        }
    }
    for method in &unsafe_methods {
        methods.remove(method);
    }
    let Some(by_instance_pack) =
        analyze_by_instance(swf, pack, &callers, &methods, owner_tags, character_id)
    else {
        return;
    };
    if !by_instance_pack.by_instance.is_empty() {
        result
            .initializers
            .insert(owner, by_instance_pack.by_instance);
        result
            .ignored_methods
            .extend(by_instance_pack.restored_methods);
    }
}

/// Component-field collection of [`analyze`].
fn analyze_component_fields(
    pool: &Avm2ConstantPool,
    instance: &Instance,
    definitions: &HashMap<String, std::sync::Arc<ComponentDefinition>>,
) -> HashMap<String, std::sync::Arc<ComponentDefinition>> {
    let mut component_fields: HashMap<String, std::sync::Arc<ComponentDefinition>> = HashMap::new();
    for trait_ in &instance.traits {
        if trait_.tag() == 0 || trait_.tag() == 6 {
            let type_index = trait_.type_or_target;
            if type_index == 0 {
                continue;
            }
            let type_index = i32::try_from(type_index).unwrap_or(i32::MAX);
            if let Some(definition) = definitions.get(&qualified_name(pool, type_index)) {
                component_fields.insert(name_of_trait(pool, trait_), definition.clone());
            }
        }
    }
    component_fields
}

/// Owner tags/character id of [`analyze`].
fn analyze_owner_tags<'a>(swf: &'a Swf, owner: &str) -> Option<(&'a [ResolvedTag], i32)> {
    let character = swf.get_character_by_class(owner);
    let document_class = swf.get_document_class();
    if document_class.as_deref() == Some(owner) {
        let id = character.and_then(character_id_of).unwrap_or(0);
        Some((&swf.tags, id))
    } else if let Some(ResolvedTag::DefineSprite(sprite)) = character {
        Some((&sprite.sub_tags, sprite.sprite_id))
    } else {
        None
    }
}

/// Constructor/frame callers of [`analyze`]; `None`
/// aborts the analysis.
fn analyze_callers(
    swf: &Swf,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    class_index: i32,
    deobfuscation_mode: i32,
    pool: &Avm2ConstantPool,
    instance: &Instance,
) -> Option<(Callers, HashSet<u32>)> {
    let constructor = convert_method(
        swf,
        abc_index,
        pack,
        class_index,
        instance.init_method,
        deobfuscation_mode,
    )?;
    let mut callers: Callers = vec![(0, constructor)];
    let mut supported_callers: HashSet<u32> = HashSet::new();
    supported_callers.insert(instance.init_method);
    let mut frame_methods: HashMap<String, i32> = HashMap::new();
    {
        let constructor_items = &callers[0].1;
        for item in &constructor_items.stmts {
            let Some((_receiver, call_name, arguments)) = stmt_call_parts(item) else {
                continue;
            };
            if call_name.as_deref() != Some("addFrameScript") || arguments.len() % 2 != 0 {
                continue;
            }
            for i in (0..arguments.len()).step_by(2) {
                let ExprKind::Lit(Lit::Int(frame, _, _)) = &arguments[i].kind else {
                    continue;
                };
                let frame = *frame;
                let target = &arguments[i + 1];
                let method = match &target.kind {
                    ExprKind::GetLex { raw, .. } => Some(raw.to_string()),
                    _ => instance_name(target),
                };
                if let Some(method) = method
                    && frame >= 0
                {
                    if frame_methods
                        .get(&method)
                        .is_some_and(|existing| *existing != frame)
                    {
                        return None;
                    }
                    frame_methods.insert(method, frame);
                }
            }
        }
    }
    for trait_ in &instance.traits {
        if !(1..=3).contains(&trait_.tag()) {
            continue;
        }
        let method = name_of_trait(pool, trait_);
        if let Some(frame) = frame_methods.get(&method).copied()
            && let Some(items) = convert_method(
                swf,
                abc_index,
                pack,
                class_index,
                trait_.method_info(),
                deobfuscation_mode,
            )
        {
            callers_entry(&mut callers, frame).extend(items.stmts);
            supported_callers.insert(trait_.method_info());
        }
    }
    Some((callers, supported_callers))
}

/// Unsafe-method scan of [`analyze`].
fn analyze_unsafe_methods(
    pool: &Avm2ConstantPool,
    pack: &ScriptPack,
    methods: &HashMap<String, Initializer>,
    supported_callers: &HashSet<u32>,
    callers: &Callers,
) -> HashSet<String> {
    let mut unsafe_methods: HashSet<String> = HashSet::new();
    let mut reference_counts: HashMap<String, i32> = HashMap::new();
    for body in &pack.abc.bodies {
        let code = Avm2Code::from_code_bytes(&body.code, Some(body));
        for instruction in &code.code {
            for (i, operand_kind) in instruction.definition.operands.iter().enumerate() {
                if *operand_kind != DAT_MULTINAME_INDEX {
                    continue;
                }
                let Some(&operand) = instruction.operands.get(i) else {
                    continue;
                };
                let method = multiname_display_name(pool, operand);
                if methods.contains_key(&method) {
                    *reference_counts.entry(method.clone()).or_insert(0) += 1;
                    let is_call = instruction.definition.code == CallProperty
                        || instruction.definition.code == CallPropVoid;
                    if !supported_callers.contains(&body.method) || !is_call {
                        unsafe_methods.insert(method);
                    }
                }
            }
        }
    }
    let mut direct_calls: HashMap<String, i32> = HashMap::new();
    for (_, body) in callers {
        for item in &body.stmts {
            if let Some((receiver, Some(name), arguments)) = stmt_call_parts(item)
                && matches!(receiver.kind, ExprKind::This { .. })
                && arguments.is_empty()
            {
                *direct_calls.entry(name).or_insert(0) += 1;
            }
        }
    }
    for method in methods.keys() {
        if reference_counts.get(method).copied().unwrap_or_default()
            != direct_calls.get(method).copied().unwrap_or_default()
        {
            unsafe_methods.insert(method.clone());
        }
    }
    unsafe_methods
}

/// By-instance bundle of [`analyze_by_instance`].
struct AnalyzeByInstance {
    by_instance: HashMap<String, BTreeMap<i32, Initializer>>,
    restored_methods: HashSet<super::MethodBodyKey>,
}

/// By-instance assembly of [`analyze`]; `None` aborts.
fn analyze_by_instance(
    swf: &Swf,
    pack: &ScriptPack,
    callers: &Callers,
    methods: &HashMap<String, Initializer>,
    owner_tags: &[ResolvedTag],
    character_id: i32,
) -> Option<AnalyzeByInstance> {
    let timeline = build_timeline(swf, owner_tags, character_id);
    let mut by_instance: HashMap<String, BTreeMap<i32, Initializer>> = HashMap::new();
    let mut restored_methods: HashSet<super::MethodBodyKey> = HashSet::new();
    for (frame_index, body) in callers {
        for item in &body.stmts {
            let Some((receiver, Some(name), arguments)) = stmt_call_parts(item) else {
                continue;
            };
            let Some(initializer) = methods.get(&name) else {
                continue;
            };
            if !matches!(receiver.kind, ExprKind::This { .. }) || !arguments.is_empty() {
                continue;
            }
            let Some(definition_character_id) = swf
                .get_character_by_class(&initializer.definition.class_name)
                .and_then(character_id_of)
            else {
                continue;
            };
            let start_frame = (*frame_index)
                .min(i32::try_from(timeline.frames.len()).unwrap_or(i32::MAX))
                .max(0);
            let mut found = false;
            for frame in timeline
                .frames
                .iter()
                .skip(usize::try_from(start_frame).unwrap_or(usize::MAX))
            {
                for state in frame.layers.values() {
                    if state.character_id == definition_character_id
                        && state.instance_name.as_deref() == initializer.instance_name.as_deref()
                        && initializer.instance_name.is_some()
                    {
                        found = true;
                    }
                }
            }
            if found {
                let instance_name = initializer.instance_name.clone()?;
                let changes = by_instance.entry(instance_name).or_default();
                if changes.contains_key(frame_index) {
                    return None;
                }
                changes.insert(*frame_index, initializer.clone());
                restored_methods.insert(body_key(&pack.abc, initializer.body.method));
            }
        }
    }
    Some(AnalyzeByInstance {
        by_instance,
        restored_methods,
    })
}
