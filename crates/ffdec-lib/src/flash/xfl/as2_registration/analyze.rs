// SPDX-License-Identifier: LGPL-3.0-or-later
//! Clip-action parameter extraction (Java
//! `As2ComponentConverter.analyze`).
//!
//! Parameters are emitted before user clip
//! handlers. Only a whole construct handler whose
//! every statement is a known literal parameter
//! is consumed; anything else aborts the analysis
//! (Java `return false`), except mixed event
//! handlers on non-component instances, which are
//! retained intact.

use std::collections::HashMap;

use crate::flash::action::Action;
use crate::flash::action::reader::read_action_list_from_bytes;
use crate::flash::action::special::ActionEnd;
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::clip_actions::ClipActionRecord;
use crate::flash::xfl::component_definition::ComponentDefinition;

use super::literal::{empty_array_expr, literal_expr, literal_name_expr, parameter_value_expr};
use super::{As2RegistrationAnalysis, InitializerKey, place_info, remove_depth, tree_for};
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;

impl As2RegistrationAnalysis {
    /// Walks the SWF (and nested sprites) extracting
    /// literal parameters from construct/initialize
    /// clip actions (Java `analyze(swf)`).
    ///
    /// Returns `false` when a component instance
    /// carries a handler that cannot be represented
    /// as Inspector parameters (Java `return false`;
    /// the caller then clears the component set).
    #[must_use]
    pub fn analyze(&mut self, swf: &Swf) -> bool {
        self.analyze_owner(swf, &swf.tags, -1)
    }

    fn analyze_owner(&mut self, swf: &Swf, tags: &[ResolvedTag], owner_id: i32) -> bool {
        let mut placed_characters: FastHashMap<i32, i32> = fast_hash_map();
        for (tag_index, tag) in tags.iter().enumerate() {
            if let ResolvedTag::DefineSprite(sprite) = tag
                && !self.bundled.contains(&sprite.sprite_id)
                && !self.analyze_owner(swf, &sprite.sub_tags, sprite.sprite_id)
            {
                return false;
            }
            if let Some(depth) = remove_depth(tag) {
                placed_characters.remove(&depth);
            }
            let Some((depth, character_id, clip_actions)) = place_info(tag) else {
                continue;
            };
            if character_id >= 0 {
                placed_characters.insert(depth, character_id);
            }
            let placed_id = placed_characters.get(&depth).copied().unwrap_or(-1);
            let Some(clip_actions) = clip_actions else {
                continue;
            };
            let definition = self.components.get(&placed_id).cloned();
            if definition.is_none() && !self.legacy_assets.contains(&placed_id) {
                continue;
            }
            let records = clip_actions.records(swf.version);
            for (record_index, record) in records.iter().enumerate() {
                let key = (owner_id, tag_index, record_index);
                if !self.analyze_record(swf, key, record, definition.as_deref()) {
                    return false;
                }
            }
        }
        true
    }

    /// One clip-action record (Java record loop).
    /// `false` aborts the whole analysis.
    fn analyze_record(
        &mut self,
        swf: &Swf,
        key: InitializerKey,
        record: &ClipActionRecord,
        definition: Option<&ComponentDefinition>,
    ) -> bool {
        let flags = &record.event_flags;
        let smart_clip_load =
            definition.is_some_and(|def| def.smart_clip) && flags.clip_event_load();
        if !flags.clip_event_construct() && !flags.clip_event_initialize() && !smart_clip_load {
            return true;
        }
        // Mixed event handlers must be retained intact.
        let mixed = (flags.clip_event_construct() && flags.clip_event_initialize())
            || (smart_clip_load && (flags.clip_event_construct() || flags.clip_event_initialize()))
            || flags.clip_event_key_up()
            || flags.clip_event_key_down()
            || flags.clip_event_mouse_up()
            || flags.clip_event_mouse_down()
            || flags.clip_event_mouse_move()
            || flags.clip_event_unload()
            || flags.clip_event_enter_frame()
            || (flags.clip_event_load() && !smart_clip_load)
            || flags.clip_event_data()
            || flags.clip_event_drag_over()
            || flags.clip_event_drag_out()
            || flags.clip_event_roll_over()
            || flags.clip_event_roll_out()
            || flags.clip_event_press()
            || flags.clip_event_release()
            || flags.clip_event_release_outside()
            || flags.clip_event_key_press();
        if mixed {
            return definition.is_none();
        }
        if definition.is_none() {
            // MX compiles these empty handlers from
            // private SmartClip parameters. They have
            // no source representation in MX; emitting
            // on(initialize) causes compiler errors on
            // save (Java rationale).
            if flags.clip_event_initialize()
                && read_action_list_from_bytes(&record.action_bytes.get_range_data(), swf.version)
                    .actions
                    .iter()
                    .all(|action| is_end_or_constant_pool(action.as_ref()))
            {
                self.initializers.insert(key, Vec::new());
            }
            return true;
        }
        let Some(definition) = definition else {
            return true;
        };
        let Some(tree) = tree_for(
            read_action_list_from_bytes(&record.action_bytes.get_range_data(), swf.version),
            swf.version,
            false,
        ) else {
            return false;
        };
        let mut values: Vec<(String, String)> = Vec::new();
        let mut arrays: HashMap<String, Vec<Option<String>>> = HashMap::new();
        for item in &tree {
            if !extract_parameter(item, definition, &mut values, &mut arrays) {
                return false;
            }
        }
        self.initializers.insert(key, values);
        true
    }
}

/// Empty MX initialize handlers carry only the
/// terminator / a constant pool (Java
/// `ActionEnd`/`ActionConstantPool` check).
fn is_end_or_constant_pool(action: &dyn Action) -> bool {
    let any = action.source_as_any();
    any.downcast_ref::<ActionEnd>().is_some() || any.downcast_ref::<ActionConstantPool>().is_some()
}

/// LinkedHashMap `put` semantics over the ordered
/// values list; returns whether the key existed
/// (Java `put(...) != null`).
fn put_value(values: &mut Vec<(String, String)>, name: &str, value: String) -> bool {
    if let Some(existing) = values.iter_mut().find(|(key, _)| key == name) {
        existing.1 = value;
        true
    } else {
        values.push((name.to_string(), value));
        false
    }
}

/// One construct-handler statement (Java tree
/// loop). `false` aborts the analysis.
fn extract_parameter(
    stmt: &crate::ir::Stmt,
    definition: &ComponentDefinition,
    values: &mut Vec<(String, String)>,
    arrays: &mut HashMap<String, Vec<Option<String>>>,
) -> bool {
    use crate::ir::{ExprKind, ExprRef, Stmt};

    // IR production wraps AS2 assignments in `Expr`
    // statements (only AVM2 SetSlot unwraps to
    // `Stmt::Assign`); accept both shapes.
    let (target, assigned_value): (&ExprRef, Option<&ExprRef>) = match stmt {
        Stmt::Assign { target, value, .. } => (target, value.as_ref()),
        Stmt::Expr(expr) => {
            let ExprKind::Assign { target, value, .. } = &expr.kind else {
                return false;
            };
            (target, value.as_ref())
        }
        _ => return false,
    };
    // Flash 5 emits _name through SetProperty
    // rather than SetVariable (empty target converts
    // to a bare `_name` name expression).
    if definition.smart_clip
        && matches!(&target.kind, ExprKind::NameExpr { text, .. } if text.as_ref() == "_name")
    {
        let Some(value) = assigned_value.and_then(literal_expr) else {
            return false;
        };
        if values.iter().any(|(key, _)| key == "_name") {
            return false;
        }
        values.push(("_name".to_string(), value));
        return true;
    }
    if let ExprKind::Member { base, display, .. } = &target.kind
        && let Some(value) = assigned_value
    {
        let name = match base.as_ref().map(|b| &b.kind) {
            Some(ExprKind::GetVariable { name, .. }) => literal_name_expr(name),
            _ => None,
        };
        let Some(name) = name else {
            return false;
        };
        let Some(value) = literal_expr(value) else {
            return false;
        };
        if value.contains(',') || value.contains('\n') || value.contains('\r') {
            return false;
        }
        let Some(array) = arrays.get_mut(&name) else {
            return false;
        };
        if display.as_ref() != array.len().to_string().as_str() {
            return false;
        }
        array.push(Some(value));
        let Some(joined) = join_literals(array) else {
            return false;
        };
        let _ = put_value(values, &name, joined);
        return true;
    }
    let name = match &target.kind {
        ExprKind::NameExpr { .. } => literal_name_expr(target),
        ExprKind::GetVariable {
            name: name_expr, ..
        } => literal_name_expr(name_expr),
        _ => None,
    };
    let Some(name) = name else {
        return false;
    };
    let parameter = definition.parameter(&name);
    let Some(assigned) = assigned_value else {
        return false;
    };
    let is_array_parameter = parameter.is_some_and(|param| param.parameter_type == "Array");
    if is_array_parameter && let ExprKind::ArrayLit(values_array) = &assigned.kind {
        arrays.insert(
            name.clone(),
            values_array.iter().map(literal_expr).collect(),
        );
    } else if is_array_parameter && empty_array_expr(assigned) {
        arrays.insert(name.clone(), Vec::new());
    }
    let Some(value) = parameter.and_then(|param| parameter_value_expr(assigned, param)) else {
        return false;
    };
    !put_value(values, &name, value)
}

/// Joins array literals (Java `String.join(",",
/// array)`; a null element declines instead of
/// throwing — documented deviation).
fn join_literals(array: &[Option<String>]) -> Option<String> {
    let mut parts: Vec<&str> = Vec::with_capacity(array.len());
    for entry in array {
        parts.push(entry.as_deref()?);
    }
    Some(parts.join(","))
}
