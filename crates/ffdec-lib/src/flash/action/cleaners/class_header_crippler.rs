// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionClassHeaderCrippler.java`:
//! neutralizes `ActionIf`s at the very beginning
//! of a class script (replaces each with a `Pop`
//! translation stub) until a non-header action is
//! reached.
//!
//! The class is only invoked from the commented-out
//! body of `Action.crippleActionsClassHeader`
//! (upstream dead code, see `clean_actions`); it is
//! ported for plugin compatibility. The
//! `SWFDecompilerAdapter` base ports as the
//! `SWFDecompilerListener::action_list_parsed`
//! hook.

use std::collections::{HashMap, HashSet};

use crate::flash::action::action_list::ActionList;
use crate::flash::action::action_local_data::ActionLocalData;
use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::flashlite::ActionStrictMode;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf4::{ActionGetVariable, ActionNot, ActionPop};
use crate::flash::action::swf5::field::ActionConstantPool;
use crate::flash::action::swf5::{
    ActionDefineLocal, ActionGetMember, ActionNewObject, ActionSetMember,
};
use crate::flash::helpers::swf_decompiler_plugin::SWFDecompilerListener;
use crate::flash::swf::container::Swf;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

/// Attempt to remove the incorrect class header
/// (Java `ActionClassHeaderCrippler`).
pub struct ActionClassHeaderCrippler;

impl ActionClassHeaderCrippler {
    /// Neutralizes leading `ActionIf`s (Java
    /// `actionListParsed`).
    pub fn action_list_parsed(&self, actions: &mut ActionList) {
        let mut list = FastActionList::new(actions);
        let mut local_data = ActionLocalData::new(
            None,
            true,
            HashMap::new(),
            HashSet::new(),
            Vec::new(),
            Vec::new(),
        );
        let mut stack = TranslateStack::new(Some(String::new()));
        let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
        {
            let mut iterator = list.iterator();
            while iterator.has_next() {
                let item = iterator.next_item();
                let action = iterator.action_of(item);
                let any = action.as_any();
                if any.downcast_ref::<ActionPush>().is_some()
                    || any.downcast_ref::<ActionGetVariable>().is_some()
                    || any.downcast_ref::<ActionGetMember>().is_some()
                    || any.downcast_ref::<ActionNot>().is_some()
                    || any.downcast_ref::<ActionNewObject>().is_some()
                    || any.downcast_ref::<ActionSetMember>().is_some()
                    || any.downcast_ref::<ActionPop>().is_some()
                    || any.downcast_ref::<ActionConstantPool>().is_some()
                    || any.downcast_ref::<ActionDefineLocal>().is_some()
                    || any.downcast_ref::<ActionStrictMode>().is_some()
                {
                    // Java passes its never-incremented
                    // `ip` (always 0) as the static
                    // operation — preserved.
                    action.action_translate(&mut local_data, &mut stack, &mut output, 0, "");
                } else if any.downcast_ref::<ActionJump>().is_some() {
                    match iterator.jump_target_of(item) {
                        Some(target) => iterator.set_current(target),
                        // Java `setCurrent(null)` ends
                        // iteration (no next item).
                        None => break,
                    }
                } else if any.downcast_ref::<ActionIf>().is_some() {
                    iterator.add_action(Box::new(ActionPop::new()));
                    iterator.prev();
                    iterator.remove();
                    iterator.next_item();
                } else {
                    break;
                }
            }
        }
        actions.set_actions(list.to_action_list().actions);
    }
}

impl SWFDecompilerListener for ActionClassHeaderCrippler {
    fn action_list_parsed(&self, actions: &mut ActionList, _swf: Option<&Swf>) {
        ActionClassHeaderCrippler::action_list_parsed(self, actions);
    }
}
