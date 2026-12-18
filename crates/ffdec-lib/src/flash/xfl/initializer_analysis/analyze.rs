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

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::avm2_instructions::{CallPropVoid, CallProperty};
use crate::flash::abc::avm2::instructions::generated::definition_table::DAT_MULTINAME_INDEX;
use crate::flash::abc::avm2::model::call_property_avm2_item::CallPropertyAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::this_avm2_item::ThisAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::ScriptPack;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::builder::build_timeline;
use crate::flash::xfl::component_definition::ComponentDefinition;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;

use super::read_initializer::read_initializer;
use super::{
    Initializer, InitializerAnalysis, body_key, character_id_of, convert_method, instance_name,
    item_name, multiname_display_name, name_of_trait, qualified_name,
};

/// Caller-items accumulator preserving insertion
/// order (Java `LinkedHashMap<Integer, List>`).
type Callers = Vec<(i32, Vec<Box<dyn GraphTargetItem>>)>;

fn callers_entry(callers: &mut Callers, frame: i32) -> &mut Vec<Box<dyn GraphTargetItem>> {
    if let Some(pos) = callers.iter().position(|(key, _)| *key == frame) {
        &mut callers[pos].1
    } else {
        callers.push((frame, Vec::new()));
        let last = callers.len() - 1;
        &mut callers[last].1
    }
}

/// Per-class analysis (Java `analyze`).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "faithful port of the Java analyze body"
)]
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
    let mut component_fields: HashMap<String, std::sync::Arc<ComponentDefinition>> = HashMap::new();
    for trait_ in &instance.traits {
        if trait_.tag() == 0 || trait_.tag() == 6 {
            let type_index = trait_.type_or_target;
            if type_index == 0 {
                continue;
            }
            let type_index = i32::try_from(type_index).unwrap_or(i32::MAX);
            if let Some(definition) = definitions.get(&qualified_name(&pool, type_index)) {
                component_fields.insert(name_of_trait(&pool, trait_), definition.clone());
            }
        }
    }
    if component_fields.is_empty() {
        return;
    }
    let owner = qualified_name(&pool, i32::try_from(instance.name).unwrap_or(i32::MAX));
    let character = swf.get_character_by_class(&owner);
    let document_class = swf.get_document_class();
    let (owner_tags, character_id): (&[ResolvedTag], i32) =
        if document_class.as_deref() == Some(owner.as_str()) {
            let id = character.and_then(character_id_of).unwrap_or(0);
            (&swf.tags, id)
        } else if let Some(ResolvedTag::DefineSprite(sprite)) = character {
            (&sprite.sub_tags, sprite.sprite_id)
        } else {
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
    let Some(constructor) = convert_method(
        swf,
        abc_index,
        pack,
        class_index,
        instance.init_method,
        deobfuscation_mode,
    ) else {
        return;
    };
    let mut callers: Callers = vec![(0, constructor)];
    let mut supported_callers: HashSet<u32> = HashSet::new();
    supported_callers.insert(instance.init_method);
    let mut frame_methods: HashMap<String, i32> = HashMap::new();
    {
        let constructor_items = &callers[0].1;
        for item in constructor_items {
            let Some(call) = item.as_any().downcast_ref::<CallPropertyAvm2Item>() else {
                continue;
            };
            if item_name(call.property_name.as_ref()).as_deref() != Some("addFrameScript")
                || call.arguments.len() % 2 != 0
            {
                continue;
            }
            for i in (0..call.arguments.len()).step_by(2) {
                let Some(frame_item) = call.arguments[i]
                    .as_any()
                    .downcast_ref::<IntegerValueAvm2Item>()
                else {
                    continue;
                };
                let frame = frame_item.int_value();
                let target = call.arguments[i + 1].as_ref();
                let method = match target.as_any().downcast_ref::<GetLexAvm2Item>() {
                    Some(get_lex) => Some(multiname_display_name(&pool, get_lex.multiname_index)),
                    None => instance_name(target),
                };
                if let Some(method) = method
                    && frame >= 0
                {
                    if frame_methods
                        .get(&method)
                        .is_some_and(|existing| *existing != frame)
                    {
                        return;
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
        let method = name_of_trait(&pool, trait_);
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
            callers_entry(&mut callers, frame).extend(items);
            supported_callers.insert(trait_.method_info());
        }
    }
    let mut unsafe_methods: HashSet<String> = HashSet::new();
    let mut reference_counts: HashMap<String, i32> = HashMap::new();
    for body in &pack.abc.bodies {
        let code =
            crate::flash::abc::avm2::avm2_code::Avm2Code::from_code_bytes(&body.code, Some(body));
        for instruction in &code.code {
            for (i, operand_kind) in instruction.definition.operands.iter().enumerate() {
                if *operand_kind != DAT_MULTINAME_INDEX {
                    continue;
                }
                let Some(&operand) = instruction.operands.get(i) else {
                    continue;
                };
                let method = multiname_display_name(&pool, operand);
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
    for (_, items) in &callers {
        for item in items {
            if let Some(call) = item.as_any().downcast_ref::<CallPropertyAvm2Item>()
                && call
                    .receiver
                    .as_any()
                    .downcast_ref::<ThisAvm2Item>()
                    .is_some()
                && call.arguments.is_empty()
                && let Some(name) = item_name(call.property_name.as_ref())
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
    let timeline = build_timeline(swf, owner_tags, character_id);
    let mut by_instance: HashMap<String, BTreeMap<i32, Initializer>> = HashMap::new();
    let mut restored_methods: HashSet<super::MethodBodyKey> = HashSet::new();
    for (frame_index, items) in &callers {
        for item in items {
            let Some(call) = item.as_any().downcast_ref::<CallPropertyAvm2Item>() else {
                continue;
            };
            let Some(name) = item_name(call.property_name.as_ref()) else {
                continue;
            };
            let Some(initializer) = methods.get(&name) else {
                continue;
            };
            if call
                .receiver
                .as_any()
                .downcast_ref::<ThisAvm2Item>()
                .is_none()
                || !call.arguments.is_empty()
            {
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
                let Some(instance_name) = initializer.instance_name.clone() else {
                    return;
                };
                let changes = by_instance.entry(instance_name).or_default();
                if changes.contains_key(frame_index) {
                    return;
                }
                changes.insert(*frame_index, initializer.clone());
                restored_methods.insert(body_key(&pack.abc, initializer.body.method));
            }
        }
    }
    if !by_instance.is_empty() {
        result.initializers.insert(owner, by_instance);
        result.ignored_methods.extend(restored_methods);
    }
}
