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
use super::{ActionBox, Classified, ReadAtPosArgs, classify, read_at_pos};

/// Outcome of [`read_at_pos_inner`].
#[derive(PartialEq)]
pub(super) enum ReadInnerOutcome {
    Done,
    ReturnEntry,
}

/// Shared state of [`read_at_pos_inner`].
pub(super) struct ReadInnerWalk<'i, 's, 'a, 'n, 'v, 'b, 'c, 'q> {
    pub(super) sis: &'s mut SwfInputStream<'i>,
    pub(super) version: i32,
    pub(super) actions: &'a mut BTreeMap<i64, ActionBox>,
    pub(super) next_offsets: &'n mut HashMap<i64, i64>,
    pub(super) start_ip: i64,
    pub(super) end_ip: i64,
    pub(super) visited_containers: &'v mut Vec<i64>,
    pub(super) boolean: &'b mut Option<&'c mut BooleanReadContext>,
    pub(super) cpool: Option<Vec<String>>,
    pub(super) entry: Option<i64>,
    pub(super) jump_queue: &'q mut VecDeque<PendingRead>,
}

/// Inner read loop of [`read_at_pos`].
pub(super) fn read_at_pos_inner(
    walk: &mut ReadInnerWalk<'_, '_, '_, '_, '_, '_, '_, '_>,
    ip_in: i64,
    mut boolean_stack: Option<Vec<Option<bool>>>,
) -> ReadInnerOutcome {
    let mut ip = ip_in;
    while walk.end_ip == -1 || walk.end_ip > ip {
        let first_read = !walk.actions.contains_key(&ip);
        if first_read {
            walk.sis.seek(ip);
            let Some(mut action) = read_action(&mut *walk.sis, walk.version) else {
                break;
            };
            action.action_base_mut().file_offset = ip;
            walk.actions.insert(ip, action);
        }
        if walk.entry.is_none() {
            walk.entry = Some(ip);
        }
        if !first_read && walk.boolean.is_none() {
            break;
        }
        match read_at_pos_gate(walk, ip, &mut boolean_stack) {
            ReadGateOutcome::ReturnEntry => return ReadInnerOutcome::ReturnEntry,
            ReadGateOutcome::BreakLoop => break,
            ReadGateOutcome::Go => {}
        }
        let action_len = if first_read {
            walk.actions
                .get(&ip)
                .map_or(0, |action| i64::from(action.get_total_action_length()))
        } else {
            walk.next_offsets.get(&ip).copied().unwrap_or(ip) - ip
        };
        if first_read {
            walk.next_offsets.insert(ip, ip + action_len);
            if let Some(action) = walk.actions.get_mut(&ip) {
                action.set_address(ip);
            }
        }
        let Some(action) = walk.actions.get(&ip) else {
            break;
        };
        let is_exit = action.action_is_exit();
        let classified = classify(action.as_ref(), ip, action_len);
        let mut current_len = action_len;
        match read_at_pos_classify(
            walk,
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
    walk: &mut ReadInnerWalk<'_, '_, '_, '_, '_, '_, '_, '_>,
    ip: i64,
    boolean_stack: &mut Option<Vec<Option<bool>>>,
) -> ReadGateOutcome {
    if walk.boolean.is_some() {
        let is_unsupported = {
            let action = walk.actions.get(&ip).map(|a| &**a);
            action.is_some_and(|action| {
                store_size(action).is_some() || is_skip_next_action(action.as_any())
            })
        };
        if is_unsupported {
            if let Some(ctx) = walk.boolean.as_deref_mut() {
                ctx.unsupported = true;
            }
            return ReadGateOutcome::ReturnEntry;
        }
        let stack_in = boolean_stack.take().unwrap_or_default();
        let merged = match walk.boolean.as_deref_mut() {
            Some(ctx) => ctx.merge(ip, stack_in),
            None => Some(stack_in),
        };
        let Some(mut merged) = merged else {
            return ReadGateOutcome::BreakLoop;
        };
        if let Some(action) = walk.actions.get(&ip).map(|a| &**a) {
            update_read_booleans(action, &mut merged);
        }
        *boolean_stack = Some(merged);
    }
    ReadGateOutcome::Go
}

/// Classified-action phase of [`read_at_pos_inner`];
/// `Ok(true)` breaks the inner loop.
fn read_at_pos_classify(
    walk: &mut ReadInnerWalk<'_, '_, '_, '_, '_, '_, '_, '_>,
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
                && let Some(pool) = &walk.cpool
                && let Some(push) = walk
                    .actions
                    .get_mut(&ip)
                    .and_then(|action| action.as_any_mut().downcast_mut::<ActionPush>())
            {
                push.constant_pool = Some(std::rc::Rc::from(pool.clone()));
            }
        }
        Classified::Pool(pool) => {
            walk.cpool = Some(pool);
        }
        Classified::If(next_ip) => {
            if walk.boolean.is_some() {
                let condition = match boolean_stack.as_mut() {
                    Some(stack) => pop_read_boolean(stack),
                    None => None,
                };
                if condition != Some(false) && next_ip >= 0 {
                    walk.jump_queue.push_back((next_ip, boolean_stack.clone()));
                }
                if condition == Some(true) {
                    break_outer = true;
                }
            } else if next_ip >= 0 {
                walk.jump_queue.push_back((next_ip, None));
            }
        }
        Classified::Jump(next_ip) => {
            if next_ip >= 0 {
                walk.jump_queue.push_back((next_ip, boolean_stack.clone()));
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
                        read_at_pos(ReadAtPosArgs {
                            sis: &mut *walk.sis,
                            version: walk.version,
                            actions: &mut *walk.actions,
                            next_offsets: &mut *walk.next_offsets,
                            ip_in: inner_start,
                            start_ip: walk.start_ip,
                            end_ip: inner_end,
                            visited_containers: &mut *walk.visited_containers,
                            outer_queue: Some(&mut sub_queue),
                            cpool_in: walk.cpool.clone(),
                            boolean: walk.boolean.as_deref_mut(),
                        });
                        walk.jump_queue.extend(sub_queue);
                    } else {
                        read_at_pos(ReadAtPosArgs {
                            sis: &mut *walk.sis,
                            version: walk.version,
                            actions: &mut *walk.actions,
                            next_offsets: &mut *walk.next_offsets,
                            ip_in: inner_start,
                            start_ip: walk.start_ip,
                            end_ip: inner_end,
                            visited_containers: &mut *walk.visited_containers,
                            outer_queue: None,
                            cpool_in: walk.cpool.clone(),
                            boolean: walk.boolean.as_deref_mut(),
                        });
                    }
                    if walk.boolean.as_ref().is_some_and(|ctx| ctx.unsupported) {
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
