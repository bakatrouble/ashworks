// SPDX-License-Identifier: LGPL-3.0-or-later
//! Inner read loop of `read_at_pos` (split for the
//! layout limit).

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::flash::action::skip_next_action::is_skip_next_action;
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::boolean_context::{
    BooleanReadContext, PendingRead, pop_read_boolean, update_read_booleans,
};
use super::super::fix::store_size;
use super::super::read_action;
use super::{ActionBox, Classified, ReadAtPosInputs, ReadAtPosOutputs, classify, read_at_pos};

/// Outcome of [`read_at_pos_inner`].
#[derive(PartialEq)]
pub(super) enum ReadInnerOutcome {
    Done,
    ReturnEntry,
}

/// Read-only-bounds inputs of [`read_at_pos_inner`];
/// the stream itself is advanced in place.
pub(super) struct ReadInnerInputs<'a, 'b> {
    pub(super) sis: &'a mut SwfInputStream<'b>,
    pub(super) version: i32,
    pub(super) start_ip: i64,
    pub(super) end_ip: i64,
}

/// Mutable outputs of [`read_at_pos_inner`].
pub(super) struct ReadInnerOutputs<'a> {
    pub(super) actions: &'a mut BTreeMap<i64, ActionBox>,
    pub(super) next_offsets: &'a mut HashMap<i64, i64>,
    pub(super) visited_containers: &'a mut Vec<i64>,
    pub(super) boolean: &'a mut Option<&'a mut BooleanReadContext>,
    pub(super) cpool: Option<Vec<String>>,
    pub(super) entry: Option<i64>,
    pub(super) jump_queue: &'a mut VecDeque<PendingRead>,
}

/// Inner read loop of [`read_at_pos`].
pub(super) fn read_at_pos_inner(
    inputs: &mut ReadInnerInputs<'_, '_>,
    outputs: &mut ReadInnerOutputs<'_>,
    ip_in: i64,
    mut boolean_stack: Option<Vec<Option<bool>>>,
) -> ReadInnerOutcome {
    let mut ip = ip_in;
    while inputs.end_ip == -1 || inputs.end_ip > ip {
        let first_read = !outputs.actions.contains_key(&ip);
        if first_read {
            inputs.sis.seek(ip);
            let Some(mut action) = read_action(&mut *inputs.sis, inputs.version) else {
                break;
            };
            action.action_base_mut().file_offset = ip;
            outputs.actions.insert(ip, action);
        }
        if outputs.entry.is_none() {
            outputs.entry = Some(ip);
        }
        if !first_read && outputs.boolean.is_none() {
            break;
        }
        match read_at_pos_gate(outputs, ip, &mut boolean_stack) {
            ReadGateOutcome::ReturnEntry => return ReadInnerOutcome::ReturnEntry,
            ReadGateOutcome::BreakLoop => break,
            ReadGateOutcome::Go => {}
        }
        let action_len = if first_read {
            outputs
                .actions
                .get(&ip)
                .map_or(0, |action| i64::from(action.get_total_action_length()))
        } else {
            outputs.next_offsets.get(&ip).copied().unwrap_or(ip) - ip
        };
        if first_read {
            outputs.next_offsets.insert(ip, ip + action_len);
            if let Some(action) = outputs.actions.get_mut(&ip) {
                action.set_address(ip);
            }
        }
        let Some(action) = outputs.actions.get(&ip) else {
            break;
        };
        let is_exit = action.action_is_exit();
        let classified = classify(action.as_ref(), ip, action_len);
        let mut current_len = action_len;
        match read_at_pos_classify(
            inputs,
            outputs,
            ip,
            first_read,
            &mut boolean_stack,
            classified,
            &mut current_len,
        ) {
            Ok(true) => break,
            Ok(false) => {}
            Err(outcome) => return outcome,
        }
        ip += current_len;
        if is_exit {
            break;
        }
    }
    ReadInnerOutcome::Done
}

/// Outcome of [`read_at_pos_gate`].
enum ReadGateOutcome {
    Go,
    BreakLoop,
    ReturnEntry,
}

/// Boolean gate of [`read_at_pos_inner`].
fn read_at_pos_gate(
    outputs: &mut ReadInnerOutputs<'_>,
    ip: i64,
    boolean_stack: &mut Option<Vec<Option<bool>>>,
) -> ReadGateOutcome {
    if outputs.boolean.is_some() {
        let is_unsupported = {
            let action = outputs.actions.get(&ip).map(|a| &**a);
            action.is_some_and(|action| {
                store_size(action).is_some() || is_skip_next_action(action.as_any())
            })
        };
        if is_unsupported {
            if let Some(ctx) = outputs.boolean.as_deref_mut() {
                ctx.unsupported = true;
            }
            return ReadGateOutcome::ReturnEntry;
        }
        let stack_in = boolean_stack.take().unwrap_or_default();
        let merged = match outputs.boolean.as_deref_mut() {
            Some(ctx) => ctx.merge(ip, stack_in),
            None => Some(stack_in),
        };
        let Some(mut merged) = merged else {
            return ReadGateOutcome::BreakLoop;
        };
        if let Some(action) = outputs.actions.get(&ip).map(|a| &**a) {
            update_read_booleans(action, &mut merged);
        }
        *boolean_stack = Some(merged);
    }
    ReadGateOutcome::Go
}

/// Classified-action phase of [`read_at_pos_inner`];
/// `Ok(true)` breaks the inner loop.
fn read_at_pos_classify(
    inputs: &mut ReadInnerInputs<'_, '_>,
    outputs: &mut ReadInnerOutputs<'_>,
    ip: i64,
    first_read: bool,
    boolean_stack: &mut Option<Vec<Option<bool>>>,
    classified: Classified,
    current_len: &mut i64,
) -> Result<bool, ReadInnerOutcome> {
    let mut break_outer = false;
    match classified {
        Classified::Push => {
            if first_read
                && let Some(pool) = &outputs.cpool
                && let Some(push) = outputs
                    .actions
                    .get_mut(&ip)
                    .and_then(|action| action.as_any_mut().downcast_mut::<ActionPush>())
            {
                push.constant_pool = Some(std::rc::Rc::from(pool.clone()));
            }
        }
        Classified::Pool(pool) => {
            outputs.cpool = Some(pool);
        }
        Classified::If(next_ip) => {
            if outputs.boolean.is_some() {
                let condition = match boolean_stack.as_mut() {
                    Some(stack) => pop_read_boolean(stack),
                    None => None,
                };
                if condition != Some(false) && next_ip >= 0 {
                    outputs
                        .jump_queue
                        .push_back((next_ip, boolean_stack.clone()));
                }
                if condition == Some(true) {
                    break_outer = true;
                }
            } else if next_ip >= 0 {
                outputs.jump_queue.push_back((next_ip, None));
            }
        }
        Classified::Jump(next_ip) => {
            if next_ip >= 0 {
                outputs
                    .jump_queue
                    .push_back((next_ip, boolean_stack.clone()));
            }
            break_outer = true;
        }
        Classified::Container(sizes, try_outer) => {
            for size in sizes {
                if size != 0 {
                    let inner_start = ip + *current_len;
                    let inner_end = ip + *current_len + size;
                    if try_outer {
                        let mut sub_queue: VecDeque<PendingRead> = VecDeque::new();
                        read_at_pos(
                            ReadAtPosInputs {
                                sis: &mut *inputs.sis,
                                version: inputs.version,
                                ip_in: inner_start,
                                start_ip: inputs.start_ip,
                                end_ip: inner_end,
                            },
                            ReadAtPosOutputs {
                                actions: &mut *outputs.actions,
                                next_offsets: &mut *outputs.next_offsets,
                                visited_containers: &mut *outputs.visited_containers,
                                outer_queue: Some(&mut sub_queue),
                                cpool_in: outputs.cpool.clone(),
                                boolean: outputs.boolean.as_deref_mut(),
                            },
                        );
                        outputs.jump_queue.extend(sub_queue);
                    } else {
                        read_at_pos(
                            ReadAtPosInputs {
                                sis: &mut *inputs.sis,
                                version: inputs.version,
                                ip_in: inner_start,
                                start_ip: inputs.start_ip,
                                end_ip: inner_end,
                            },
                            ReadAtPosOutputs {
                                actions: &mut *outputs.actions,
                                next_offsets: &mut *outputs.next_offsets,
                                visited_containers: &mut *outputs.visited_containers,
                                outer_queue: None,
                                cpool_in: outputs.cpool.clone(),
                                boolean: outputs.boolean.as_deref_mut(),
                            },
                        );
                    }
                    if outputs.boolean.as_ref().is_some_and(|ctx| ctx.unsupported) {
                        return Err(ReadInnerOutcome::ReturnEntry);
                    }
                    *current_len += size;
                }
            }
        }
        Classified::Other => {}
    }
    Ok(break_outer)
}
