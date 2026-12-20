// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/ActionTreeOperation.java`:
//! post-translation hook run over the produced
//! action tree by `Action.actionsToSource`
//! (Java `Action.java:1017`); tag-side call sites
//! (`DoActionTag`/`DoInitActionTag`/`ButtonAction`
//! `getActionScriptSource`) belong to the tags module
//! and integrate against this trait.

use crate::graph::graph_target_item::GraphTargetItem;

/// Operation on an action tree (Java
/// `ActionTreeOperation`).
pub trait ActionTreeOperation {
    /// Runs the operation on the tree (Java `run`).
    fn run(&self, tree: &mut Vec<Box<dyn GraphTargetItem>>);
}
