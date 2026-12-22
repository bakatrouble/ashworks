// SPDX-License-Identifier: LGPL-3.0-or-later
//! `getIgnoredSwitches` split of `AVM2Graph`
//! (finally-kind detection; see `before_loops`).

use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::current_arena;
use crate::graph::item_arena::with_item;
use crate::graph::throw_state::ThrowState;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::{FINALLY_KIND_REGISTER_BASED, FINALLY_KIND_STACK_BASED};

impl Avm2Graph {
    /// Java `getIgnoredSwitches`.
    pub(super) fn get_ignored_switches_impl(
        &self,
        graph: &mut GraphContext,
        local_data: &mut Avm2LocalData,
        all_parts: &[GraphPartRef],
        throw_states: &[ThrowState],
    ) {
        let Some(body) = &self.body else {
            return;
        };
        for (index, exception) in body.exceptions.iter().enumerate() {
            let e = i32::try_from(index).unwrap_or(i32::MAX);
            if !is_finally_exception(exception) {
                continue;
            }
            self.get_ignored_one(graph, local_data, all_parts, throw_states, e, exception);
        }
    }
}
use super::finally_apply::is_finally_exception;

/// Stack/register probe of [`Avm2Graph::get_ignored_handler`].
pub(super) fn get_ignored_probe(
    handler_part: &GraphPartRef,
    handler_start: &GraphPartRef,
    finally_part: Option<&GraphPartRef>,
    target_output: &[ItemId],
    stack: &mut TranslateStack,
) -> Option<(i32, Option<i32>, Option<i32>)> {
    let next_parts_len = handler_part.borrow().next_parts.len();
    let can_enter_finally = part_eq(handler_part, handler_start)
        || (next_parts_len == 1 && finally_part.is_some_and(|part| part.borrow().refs.len() > 1));
    if can_enter_finally
        && stack.size() == 1
        && let Some(peeked) = stack.peek_rc()
        && let Some(int_item) = peeked.as_any().downcast_ref::<IntegerValueAvm2Item>()
    {
        return Some((FINALLY_KIND_STACK_BASED, None, Some(int_item.value)));
    }
    if can_enter_finally
        && target_output.len() >= 2
        && let Some(last) = target_output.last().and_then(|id| {
            current_arena().and_then(|arena| {
                arena
                    .borrow()
                    .get(*id)
                    .as_any()
                    .downcast_ref::<SetLocalAvm2Item>()
                    .map(SetLocalAvm2Item::arena_copy)
            })
        })
        && target_output
            .get(target_output.len() - 2)
            .is_some_and(|id| {
                current_arena().is_some_and(|arena| {
                    arena
                        .borrow()
                        .get(*id)
                        .as_any()
                        .downcast_ref::<SetLocalAvm2Item>()
                        .is_some()
                })
            })
        && last.get_value().is_some_and(|__value_id| {
            with_item(__value_id, |value| {
                value
                    .as_any()
                    .downcast_ref::<IntegerValueAvm2Item>()
                    .is_some()
            })
            .unwrap_or(false)
        })
    {
        let int_value = last.get_value().map_or(0, |__value_id| {
            with_item(__value_id, |value| {
                value
                    .as_any()
                    .downcast_ref::<IntegerValueAvm2Item>()
                    .map_or(0, |item| item.value)
            })
            .unwrap_or(0)
        });
        return Some((
            FINALLY_KIND_REGISTER_BASED,
            Some(last.reg_index),
            Some(int_value),
        ));
    }
    None
}
