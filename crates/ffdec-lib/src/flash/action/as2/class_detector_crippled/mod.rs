// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/as2/ActionScript2ClassDetectorCrippled.java`:
//! detects AS2 classes in `DoInitAction` scripts whose
//! class headers were stripped by the class-header
//! crippler (double-negation guards over the flat
//! command list instead of `if` guards).
//!
//! Upstream this class has no callers (verified by
//! repository-wide search: the only
//! `ActionClassHeaderCrippler` caller body is commented
//! out upstream, and this detector documents that it
//! requires that crippler); it is ported as faithful
//! dead code, like the crippler itself (6e-80), and is
//! invoked nowhere in the port.
//!
//! Split: `content` (class-content prologue + assembly,
//! shared shapes with the `class_detector` port),
//! `member_loop` (trait collection loop), `variants`
//! (the flat double-negation guard shapes); the
//! `addProperty` branch and path helpers are reused
//! from `class_detector` (identical upstream bodies).
//!
//! Documented deviations: port-wide clone rules (see
//! the `class_detector` module doc); the WARNING log
//! on detection failure is dropped; out-of-range
//! guard reads stop the variant scan instead of
//! Java's `IndexOutOfBoundsException`.

pub mod content;
pub mod member_loop;
pub mod variants;

use std::collections::HashMap;

use crate::flash::action::action_local_data::UninitializedClassTraits;
use crate::graph::graph_target_item::GraphTargetItem;

/// Crippled-header AS2 class detector entry point
/// (Java `ActionScript2ClassDetectorCrippled`).
pub struct ActionScript2ClassDetectorCrippled;

impl ActionScript2ClassDetectorCrippled {
    /// Checks a command list for AS2 classes (Java
    /// `checkClass`): works on a local copy and
    /// replaces `commands` only when something was
    /// detected.
    pub fn check_class(
        uninitialized_class_traits: &UninitializedClassTraits,
        commands: &mut Vec<Box<dyn GraphTargetItem>>,
        variables: &HashMap<String, Box<dyn GraphTargetItem>>,
        script_path: &str,
    ) {
        let mut local_commands: Vec<Box<dyn GraphTargetItem>> =
            commands.iter().map(|item| item.clone_box()).collect();
        let mut changed = false;
        for pos in 0..local_commands.len() {
            if variants::check_if_variants(
                uninitialized_class_traits,
                &mut local_commands,
                variables,
                pos,
                script_path,
            ) {
                changed = true;
            }
        }
        if changed {
            *commands = local_commands;
        }
    }
}
