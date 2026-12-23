// SPDX-License-Identifier: LGPL-3.0-or-later
//! After-part search phases of the try
//! detection walk (split of
//! `check_try_detect_walk.rs` for the layout
//! limit).

use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph_part::{contains_part, part_eq};
use crate::graph::reachability::common_part::get_most_common_part;

use super::check_try_detect_walk::TryDetectWalk;

impl TryDetectWalk<'_, '_> {
    /// First-part-outside fallback search.
    pub(super) fn after_fallback(&mut self) {
        if self.catched_exceptions.is_empty() || self.after_part.is_some() {
            return;
        }
        let first = self.catched_exceptions[0].clone();
        let borrowed = self.cx.inputs.local_data.borrow();
        if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
            // `data` borrow must end before the &mut graph
            // reachability walk copies it; scope the call.
            let data_copy = Avm2LocalData::from_other(data);
            drop(borrowed);
            self.after_part = self.owner.search_first_part_outside_try_catch(
                self.graph,
                &data_copy,
                &first,
                self.cx.output.loops,
                self.cx.inputs.all_parts,
            );
            let in_finally_bodies = {
                let borrowed2 = self.cx.inputs.local_data.borrow();
                borrowed2
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .is_some_and(|data2| {
                        data2.finally_body_parts.values().any(|candidate| {
                            self.after_part
                                .as_ref()
                                .is_some_and(|after| part_eq(candidate, after))
                        })
                    })
            };
            if in_finally_bodies {
                self.after_part = None;
            }
        }
    }

    /// Catch-after parts collection + resolution.
    pub(super) fn catch_after(&mut self) {
        if self.after_part.is_none() {
            for (idx, _ex) in self.catched_exceptions.iter().enumerate() {
                let e_id = self.catched_ids.get(idx).copied().unwrap_or(-1);
                for throw_state in self.cx.inputs.throw_states.iter() {
                    if throw_state.exception_id == e_id
                        && let Some(target) = &throw_state.target_part
                        && let Some(possible_after) =
                            super::throw_state_queries::find_nearest_part_outside_catch(
                                target,
                                &throw_state.catch_parts,
                            )
                        && !contains_part(self.stop_part, &possible_after)
                    {
                        self.catch_after_parts.push(possible_after);
                    }
                }
            }
            if self.catch_after_parts.len() == 1 {
                self.after_part = self.catch_after_parts.first().cloned();
            } else if self.catch_after_parts.len() > 1 {
                let borrowed = self.cx.inputs.local_data.borrow();
                if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                    self.after_part = get_most_common_part(
                        self.graph,
                        data,
                        &self.catch_after_parts.clone(),
                        self.cx.output.loops,
                        self.cx.inputs.throw_states,
                        self.stop_part,
                    );
                }
            }
        }
        if self
            .after_part
            .as_ref()
            .is_some_and(|after| part_eq(after, self.part))
        {
            self.after_part = None;
        }
        self.ex_after_part = self.after_part.clone();
    }
}
