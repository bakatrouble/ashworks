// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trailing script-end stripping of `Graph`
//! (split of `Graph.java`): `processScriptEnd`.
//!
//! FLEX-282 step 6b moved this pass to the IR
//! boundary, but the IR tail-chain reach over
//! converted statements cannot replicate the
//! legacy item-tree reach (function/class bodies
//! are expression-nested post-conversion, and
//! stripping there changes AS2 final-process
//! inputs). It stays legacy here — running in
//! `translate` pre-conversion as upstream — until
//! the step-7 print flip produces IR directly.

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::loop_item::as_loop_item;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::switch_item::SwitchItem;

impl Graph {
    /// Removes trailing script ends (Java
    /// `processScriptEnd`).
    pub fn process_script_end(ret: &mut Vec<Box<dyn GraphTargetItem>>) {
        if ret
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<ScriptEndItem>().is_some())
        {
            ret.pop();
            Self::process_script_end(ret);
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
                Self::process_script_end(sub);
            }
        }
    }
}
