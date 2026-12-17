// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jump-queue action-list reading and `fixActionList`
//! (ports of `ActionListReader.readActionListAtPos` /
//! `readActionList` / `fixActionList` and helpers).
//!
//! Documented deviations: see the `reader` module doc
//! (no boolean-context mode, no plugin fire); Java
//! identity maps (`Map<Action, ...>`) port as index
//! maps over the current list (actions are cloned at
//! list boundaries, as elsewhere in the port).

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::flash::action::action::Action;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction};
use crate::flash::action::swf5::field_with::ActionWith;
use crate::flash::action::swf7::field::ActionDefineFunction2;
use crate::flash::action::swf7::try_action::ActionTry;
use crate::flash::swf_input_stream::SwfInputStream;

use crate::flash::action::special::ActionDeobfuscateJump;

use super::read_action;

type ActionBox = Box<dyn Action>;

/// Container part sizes (Java `getContainerSizes`).
pub(crate) fn container_sizes(action: &dyn Action) -> Option<Vec<i64>> {
    let any = action.as_any();
    any.downcast_ref::<ActionDefineFunction>()
        .map(super::super::swf5::field::ActionDefineFunction::get_container_sizes)
        .or_else(|| {
            any.downcast_ref::<ActionWith>()
                .map(super::super::swf5::field_with::ActionWith::get_container_sizes)
        })
        .or_else(|| {
            any.downcast_ref::<ActionDefineFunction2>()
                .map(super::super::swf7::field::ActionDefineFunction2::get_container_sizes)
        })
        .or_else(|| {
            any.downcast_ref::<ActionTry>()
                .map(super::super::swf7::try_action::ActionTry::get_container_sizes)
        })
}

/// Sets one container part size (Java
/// `setContainerSize`).
pub(crate) fn set_container_size(action: &mut dyn Action, index: usize, size: i64) {
    let size32 = i32::try_from(size).unwrap_or(i32::MAX);
    let any = action.as_any_mut();
    if let Some(df) = any.downcast_mut::<ActionDefineFunction>() {
        df.code_size = size32;
    } else if let Some(w) = any.downcast_mut::<ActionWith>() {
        w.code_size = size32;
    } else if let Some(df2) = any.downcast_mut::<ActionDefineFunction2>() {
        df2.code_size = size32;
    } else if let Some(try_action) = any.downcast_mut::<ActionTry>() {
        match index {
            0 => try_action.try_size = size,
            1 if try_action.catch_block_flag => try_action.catch_size = size,
            1 | 2 => try_action.finally_size = size,
            _ => {}
        }
    }
}

/// Header size for container actions (Java
/// `GraphSourceItemContainer.getHeaderSize`, which is
/// `getBytesLength()`: content bytes (header only, body
/// excluded) plus the action header). Non-containers
/// report their total length.
pub(crate) fn header_len(action: &dyn Action) -> i64 {
    if container_sizes(action).is_some() {
        i64::from(
            action
                .action_base()
                .bytes_length_for(action.content_bytes_length()),
        )
    } else {
        i64::from(action.get_total_action_length())
    }
}

pub(crate) fn is_try(action: &dyn Action) -> bool {
    action.as_any().downcast_ref::<ActionTry>().is_some()
}

pub(crate) fn is_jump_action(action: &dyn Action) -> bool {
    let any = action.as_any();
    any.downcast_ref::<ActionJump>().is_some()
        || any.downcast_ref::<ActionDeobfuscateJump>().is_some()
}

/// Java else-if classification for the reader loop.
enum Classified {
    Push,
    Pool(Vec<String>),
    If(i64),
    Jump(i64),
    Container(Vec<i64>, bool),
    Other,
}

fn classify(action: &dyn Action, ip: i64, len: i64) -> Classified {
    if action.as_any().downcast_ref::<ActionPush>().is_some() {
        Classified::Push
    } else if let Some(pool_action) = action.as_any().downcast_ref::<ActionConstantPool>() {
        Classified::Pool(pool_action.constant_pool.clone())
    } else if action.as_any().downcast_ref::<ActionIf>().is_some() {
        Classified::If(ip + len + jump_offset_of(action))
    } else if is_jump_action(action) {
        Classified::Jump(ip + len + jump_offset_of(action))
    } else if let Some(sizes) = container_sizes(action) {
        Classified::Container(sizes, is_try(action))
    } else {
        Classified::Other
    }
}

/// Queue-driven reader (Java `readActionListAtPos`
/// without the boolean-context variant). Returns the
/// entry action address.
#[allow(clippy::too_many_arguments, reason = "mirrors the Java statics")]
#[allow(clippy::too_many_lines, reason = "Java loop ported as written")]
#[allow(
    clippy::cognitive_complexity,
    reason = "Java queue loop ported as written"
)]
pub(crate) fn read_at_pos(
    sis: &mut SwfInputStream<'_>,
    version: i32,
    actions: &mut BTreeMap<i64, ActionBox>,
    next_offsets: &mut HashMap<i64, i64>,
    ip_in: i64,
    start_ip: i64,
    end_ip: i64,
    visited_containers: &mut Vec<i64>,
    outer_queue: Option<&mut VecDeque<i64>>,
    cpool_in: Option<Vec<String>>,
) -> Option<i64> {
    if visited_containers.contains(&ip_in) {
        return None;
    }
    visited_containers.push(ip_in);
    let mut outer_queue = outer_queue;
    let mut cpool = cpool_in;
    let mut entry: Option<i64> = None;
    let mut jump_queue: VecDeque<i64> = VecDeque::new();
    jump_queue.push_back(ip_in);
    while let Some(mut ip) = jump_queue.pop_front() {
        if ip < start_ip {
            continue;
        }
        if end_ip != -1 && ip >= end_ip {
            if let Some(queue) = &mut outer_queue {
                queue.push_back(ip);
            }
            continue;
        }
        while end_ip == -1 || end_ip > ip {
            let first_read = !actions.contains_key(&ip);
            if first_read {
                sis.seek(ip);
                let Some(mut action) = read_action(sis, version) else {
                    break;
                };
                action.action_base_mut().file_offset = ip;
                actions.insert(ip, action);
            }
            if entry.is_none() {
                entry = Some(ip);
            }
            if !first_read {
                break;
            }
            let action_len = actions
                .get(&ip)
                .map_or(0, |action| i64::from(action.get_total_action_length()));
            next_offsets.insert(ip, ip + action_len);
            let mut current_len = action_len;
            if let Some(action) = actions.get_mut(&ip) {
                action.set_address(ip);
            }
            let Some(action) = actions.get(&ip) else {
                break;
            };
            let is_exit = action.action_is_exit();
            let classified = classify(action.as_ref(), ip, current_len);
            let mut break_outer = false;
            match classified {
                Classified::Push => {
                    if let Some(pool) = &cpool
                        && let Some(push) = actions
                            .get_mut(&ip)
                            .and_then(|action| action.as_any_mut().downcast_mut::<ActionPush>())
                    {
                        push.constant_pool = Some(pool.clone());
                    }
                }
                Classified::Pool(pool) => {
                    cpool = Some(pool);
                }
                Classified::If(next_ip) => {
                    if next_ip >= 0 {
                        jump_queue.push_back(next_ip);
                    }
                }
                Classified::Jump(next_ip) => {
                    if next_ip >= 0 {
                        jump_queue.push_back(next_ip);
                    }
                    break_outer = true;
                }
                Classified::Container(sizes, try_outer) => {
                    for size in sizes {
                        if size != 0 {
                            let inner_start = ip + current_len;
                            let inner_end = ip + current_len + size;
                            if try_outer {
                                let mut sub_queue: VecDeque<i64> = VecDeque::new();
                                read_at_pos(
                                    sis,
                                    version,
                                    actions,
                                    next_offsets,
                                    inner_start,
                                    start_ip,
                                    inner_end,
                                    visited_containers,
                                    Some(&mut sub_queue),
                                    cpool.clone(),
                                );
                                jump_queue.extend(sub_queue);
                            } else {
                                read_at_pos(
                                    sis,
                                    version,
                                    actions,
                                    next_offsets,
                                    inner_start,
                                    start_ip,
                                    inner_end,
                                    visited_containers,
                                    None,
                                    cpool.clone(),
                                );
                            }
                            current_len += size;
                        }
                    }
                }
                Classified::Other => {}
            }
            if break_outer {
                break;
            }
            ip += current_len;
            if is_exit {
                break;
            }
        }
    }
    entry
}

pub(crate) fn jump_offset_of(action: &dyn Action) -> i64 {
    let any = action.as_any();
    if let Some(if_action) = any.downcast_ref::<ActionIf>() {
        i64::from(if_action.get_jump_offset())
    } else if let Some(jump) = any.downcast_ref::<ActionJump>() {
        i64::from(jump.get_jump_offset())
    } else if let Some(deobfuscate) = any.downcast_ref::<ActionDeobfuscateJump>() {
        i64::from(deobfuscate.jump.get_jump_offset())
    } else {
        0
    }
}
