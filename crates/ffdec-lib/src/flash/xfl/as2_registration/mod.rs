// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 registration + clip-action parameter analysis
//! (Java `As2ComponentConverter.hasRegistration` /
//! `analyze` / `literal` / `parameterValue` /
//! `emptyArray`), ported as a standalone analysis
//! module mirroring the 6e-88 initializer analysis.
//!
//! The Java constructor's selection phase
//! (SmartClipRuntime signature matching, SWC
//! declaration dependency collection, bundled /
//! legacy asset computation, nested-component
//! pruning) and the emission phase (`parameters`
//! XML via `XFLXmlWriter`, `initializeLibraryNames`,
//! `swcItem`, `runtime`) stay with the XFL lane
//! (consumer seam); callers supply the selected
//! `components` / `legacy_assets` / `bundled` sets.
//!
//! Documented deviations:
//! - Java keys `components` by `CharacterTag`
//!   identity and `initializers` by
//!   `CLIPACTIONRECORD` identity; the port keys by
//!   character id and by `(owner character id,
//!   tag index within the owner, record index)`
//!   ([`InitializerKey`]).
//! - Java `String.join` over a list containing a
//!   null literal throws; the port declines
//!   (returns `false` / no match) instead.
//! - `checkInterrupted` has no port equivalent
//!   (no interruption model) and is skipped.
//! - Tree conversion failures (`Err` from the port
//!   second-pass channel) read as no tree: no
//!   registration match, or an aborted analysis.

pub mod analyze;
pub mod literal;
pub mod registration;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::flash::action::ActionList;
use crate::flash::action::action_graph::translate::TranslateViaGraphParams;
use crate::flash::action::cleaners::actions_to_tree;
use crate::flash::tags::base::depth_tag::DepthTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::xfl::component_definition::ComponentDefinition;
use crate::graph::graph_target_item::GraphTargetItem;

/// Initializer key: (owner character id, tag
/// index within the owner, clip-action record
/// index). The root timeline uses owner `-1`.
pub type InitializerKey = (i32, usize, usize);

/// Registration-analysis state (Java fields
/// `components` / `legacyAssets` / `bundled` /
/// `initializers`).
#[derive(Debug, Clone, Default)]
pub struct As2RegistrationAnalysis {
    components: HashMap<i32, std::sync::Arc<ComponentDefinition>>,
    legacy_assets: HashSet<i32>,
    bundled: HashSet<i32>,
    initializers: HashMap<InitializerKey, Vec<(String, String)>>,
}

impl As2RegistrationAnalysis {
    /// Builds the analysis state from the
    /// constructor-selected sets (Java constructor
    /// tail; selection itself is the consumer seam).
    #[must_use]
    pub fn new(
        components: HashMap<i32, std::sync::Arc<ComponentDefinition>>,
        legacy_assets: HashSet<i32>,
        bundled: HashSet<i32>,
    ) -> Self {
        Self {
            components,
            legacy_assets,
            bundled,
            initializers: HashMap::new(),
        }
    }

    /// Whether the character is a selected
    /// component (Java `isComponent`).
    #[must_use]
    pub fn is_component(&self, character_id: i32) -> bool {
        self.components.contains_key(&character_id)
    }

    /// Whether the character is bundled with a
    /// compiled component (Java
    /// `isBundledCharacter`).
    #[must_use]
    pub fn is_bundled_character(&self, character_id: i32) -> bool {
        self.bundled.contains(&character_id)
    }

    /// Whether the character is a legacy (MX v1)
    /// asset (Java `isLegacyCharacter`).
    #[must_use]
    pub fn is_legacy_character(&self, character_id: i32) -> bool {
        self.legacy_assets.contains(&character_id)
    }

    /// Whether the clip-action record was consumed
    /// as a parameter initializer (Java
    /// `isConsumedClipAction`).
    #[must_use]
    pub fn is_consumed_clip_action(&self, key: &InitializerKey) -> bool {
        self.initializers.contains_key(key)
    }

    /// Extracted parameter values for a consumed
    /// record, in emission order (Java
    /// `initializers` map values).
    #[must_use]
    pub fn initializer_for(&self, key: &InitializerKey) -> Option<&[(String, String)]> {
        self.initializers.get(key).map(Vec::as_slice)
    }
}

/// Converts an action list to a graph tree (Java
/// `Action.actionsToTree` with fresh registries;
/// `None` on conversion failure).
pub(super) fn tree_for(
    actions: ActionList,
    version: i32,
    inside_do_init_action: bool,
) -> Option<Vec<Box<dyn GraphTargetItem>>> {
    let params = TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(actions.actions)),
        version,
        static_operation: 0,
        path: String::new(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
    };
    actions_to_tree(&params).ok().map(|(mut tree, captured)| {
        // FLEX-282 step 6b: `processScriptEnd` and the
        // single-use label un-naming moved to the IR
        // conversion boundaries; this legacy-tree
        // consumer re-applies them so the analysis
        // sees the same tree shape as before the cut.
        process_script_end_legacy(&mut tree);
        if let Some(data) = &captured {
            // Pre-merge counts (this consumer does not
            // run processIfGotos; the analysis only
            // succeeds on flat goto-free scripts where
            // the sets coincide).
            let mut counts: HashMap<String, i32> = HashMap::new();
            for label in data.goto_labels.iter().flatten() {
                *counts.entry(label.clone()).or_insert(0) += 1;
            }
            let single_use: HashSet<String> = counts
                .into_iter()
                .filter_map(|(label, count)| (count == 1).then_some(label))
                .collect();
            null_single_use_labels_legacy(&mut tree, &single_use);
        }
        tree
    })
}

/// Legacy-tree `processScriptEnd` (Java
/// `Graph.processScriptEnd`; consumer-side copy for
/// the legacy-tree analysis consumer).
fn process_script_end_legacy(ret: &mut Vec<Box<dyn GraphTargetItem>>) {
    use crate::graph::block::{block_subs_mut, is_block_item};
    use crate::graph::model::loop_item::as_loop_item;
    use crate::graph::model::script_end_item::ScriptEndItem;
    use crate::graph::model::switch_item::SwitchItem;
    if ret
        .last()
        .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
    {
        ret.pop();
        process_script_end_legacy(ret);
        return;
    }
    let last_is_block = ret.last().is_some_and(|last| is_block_item(last.as_ref()));
    if !last_is_block {
        return;
    }
    let last_idx = ret.len() - 1;
    if ret[last_idx]
        .as_any()
        .downcast_ref::<SwitchItem>()
        .is_some()
    {
        return;
    }
    if as_loop_item(ret[last_idx].as_ref()).is_some() {
        return;
    }
    if let Some(subs) = block_subs_mut(&mut ret[last_idx]) {
        for sub in subs {
            process_script_end_legacy(sub);
        }
    }
}

/// Legacy-tree single-use label un-naming (Java
/// shared-goto mutation; consumer-side copy).
fn null_single_use_labels_legacy(
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    single_use: &HashSet<String>,
) {
    use crate::graph::block::{block_subs_mut, is_block_item};
    use crate::graph::model::goto_item::GotoItem;
    for item in list.iter_mut() {
        if let Some(gi) = item.as_any_mut().downcast_mut::<GotoItem>()
            && gi
                .label_name
                .as_ref()
                .is_some_and(|label| single_use.contains(label))
        {
            gi.label_name = None;
        }
        if is_block_item(item.as_ref())
            && let Some(subs) = block_subs_mut(item)
        {
            for sub in subs {
                null_single_use_labels_legacy(sub, single_use);
            }
        }
    }
}

/// Place-object shape (Java
/// `PlaceObjectTypeTag`): depth, character id,
/// clip actions when present.
pub(super) fn place_info(tag: &ResolvedTag) -> Option<(i32, i32, Option<&ClipActions>)> {
    match tag {
        ResolvedTag::PlaceObject(place) => Some((place.depth, place.character_id, None)),
        ResolvedTag::PlaceObject2(place) => {
            Some((place.depth, place.character_id, place.clip_actions.as_ref()))
        }
        ResolvedTag::PlaceObject3(place) => {
            Some((place.depth, place.character_id, place.clip_actions.as_ref()))
        }
        ResolvedTag::PlaceObject4(place) => {
            Some((place.depth, place.character_id, place.clip_actions.as_ref()))
        }
        _ => None,
    }
}

/// Remove-object depth (Java `RemoveTag`).
pub(super) fn remove_depth(tag: &ResolvedTag) -> Option<i32> {
    match tag {
        ResolvedTag::RemoveObject(remove) => Some(remove.get_depth()),
        ResolvedTag::RemoveObject2(remove) => Some(remove.get_depth()),
        _ => None,
    }
}
