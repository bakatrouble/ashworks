// SPDX-License-Identifier: LGPL-3.0-or-later
//! Goto processing of `Graph` (split of `Graph.java`):
//! `processIfGotos` (moved from `goto_processing` for the
//! layout gate; mapping stays obvious).

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::if_item::IfItem;

impl Graph {
    /// Processes if-gotos (Java `processIfGotos`): merges
    /// branch gotos to the same label into one goto after
    /// the if.
    #[allow(clippy::expect_used, reason = "Java dereferences checked if branches")]
    pub fn process_if_gotos(
        all_gotos: &mut Vec<GotoItem>,
        list: &mut Vec<Box<dyn GraphTargetItem>>,
    ) {
        let mut i = 0;
        while i < list.len() {
            if is_block_item(list[i].as_ref())
                && let Some(subs) = block_subs_mut(&mut list[i])
            {
                for sub in subs {
                    Self::process_if_gotos(all_gotos, sub);
                }
            }
            if list[i].as_any().downcast_ref::<IfItem>().is_none() {
                i += 1;
                continue;
            }
            // Phase 1 (Java, literal): both branches end in
            // gotos -> drop everything after the if.
            let both_end_goto = {
                let ifi = list[i].as_any().downcast_ref::<IfItem>().expect("checked");
                ends_with_goto(&ifi.on_true) && ends_with_goto(&ifi.on_false)
            };
            if both_end_goto {
                while list.len() > i + 1 {
                    list.remove(i + 1);
                }
            }
            // Phase 2: merge same-label branch gotos.
            if both_end_goto {
                let (label_true, label_false, merged) = {
                    let ifi = list[i].as_any().downcast_ref::<IfItem>().expect("checked");
                    let goto_true = ifi.on_true.last().expect("checked");
                    let goto_false = ifi.on_false.last().expect("checked");
                    let gt = goto_true
                        .as_any()
                        .downcast_ref::<GotoItem>()
                        .expect("checked");
                    let gf = goto_false
                        .as_any()
                        .downcast_ref::<GotoItem>()
                        .expect("checked");
                    let merged = if gt.target_commands.is_some() {
                        goto_true.clone_box()
                    } else {
                        goto_false.clone_box()
                    };
                    (gt.label_name.clone(), gf.label_name.clone(), merged)
                };
                if label_true.is_some() && label_true == label_false {
                    let ifi = list[i]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    ifi.on_true.pop();
                    ifi.on_false.pop();
                    list.insert(i + 1, merged);
                    if let Some(label) = &label_true
                        && let Some(pos) = all_gotos
                            .iter()
                            .position(|goto| goto.label_name.as_ref() == Some(label))
                    {
                        all_gotos.remove(pos);
                    }
                }
            }
            // Phase 3: single-branch goto followed by the
            // same goto after the if.
            let phase3 = {
                let ifi = list[i].as_any().downcast_ref::<IfItem>().expect("checked");
                !ifi.on_true.is_empty() && ifi.on_false.is_empty() && ends_with_goto(&ifi.on_true)
            };
            if phase3 && i + 1 < list.len() {
                let next_label = list[i + 1]
                    .as_any()
                    .downcast_ref::<GotoItem>()
                    .and_then(|gi| gi.label_name.clone());
                if let Some(next_label) = next_label {
                    let ifi = list[i]
                        .as_any_mut()
                        .downcast_mut::<IfItem>()
                        .expect("checked");
                    let branch_label = ifi.on_true.last().and_then(|last| {
                        last.as_any()
                            .downcast_ref::<GotoItem>()
                            .and_then(|gi| gi.label_name.clone())
                    });
                    if branch_label.as_ref() == Some(&next_label) {
                        ifi.on_true.pop();
                    }
                }
            }
            i += 1;
        }
    }
}

fn ends_with_goto(list: &[Box<dyn GraphTargetItem>]) -> bool {
    list.last()
        .is_some_and(|last| last.as_any().downcast_ref::<GotoItem>().is_some())
}
