// SPDX-License-Identifier: LGPL-3.0-or-later
//! Jump-queue action-list reading and `fixActionList`
//! (ports of `ActionListReader.readActionListAtPos` /
//! `readActionList` / `fixActionList` and helpers).
//!
//! Documented deviations: see the `reader` module doc
//! (boolean-context mode and plugin fire ported in
//! 6e-82); Java
//! identity maps (`Map<Action, ...>`) port as index
//! maps over the current list (actions are cloned at
//! list boundaries, as elsewhere in the port).

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::flash::action::action::Action;
use crate::flash::action::skip_next_action::is_skip_next_action;
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction};

use super::boolean_context::{
    BooleanReadContext, PendingRead, pop_read_boolean, update_read_booleans,
};
use super::fix::store_size;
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
        .map(ActionDefineFunction::get_container_sizes)
        .or_else(|| {
            any.downcast_ref::<ActionWith>()
                .map(ActionWith::get_container_sizes)
        })
        .or_else(|| {
            any.downcast_ref::<ActionDefineFunction2>()
                .map(ActionDefineFunction2::get_container_sizes)
        })
        .or_else(|| {
            any.downcast_ref::<ActionTry>()
                .map(ActionTry::get_container_sizes)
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

/// Arguments for [`read_at_pos`].
pub(crate) struct ReadAtPosArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7> {
    pub sis: &'a2 mut SwfInputStream<'a1>,
    pub version: i32,
    pub actions: &'a3 mut BTreeMap<i64, ActionBox>,
    pub next_offsets: &'a4 mut HashMap<i64, i64>,
    pub ip_in: i64,
    pub start_ip: i64,
    pub end_ip: i64,
    pub visited_containers: &'a5 mut Vec<i64>,
    pub outer_queue: Option<&'a6 mut VecDeque<PendingRead>>,
    pub cpool_in: Option<Vec<String>>,
    pub boolean: Option<&'a7 mut BooleanReadContext>,
}

/// Queue-driven reader (Java `readActionListAtPos`
/// with the boolean-context variant when
/// `boolean` is present). Returns the entry
/// action address.
#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
#[expect(
    clippy::cognitive_complexity,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
pub(crate) fn read_at_pos(args: ReadAtPosArgs<'_, '_, '_, '_, '_, '_, '_>) -> Option<i64> {
    let ReadAtPosArgs {
        sis,
        version,
        actions,
        next_offsets,
        ip_in,
        start_ip,
        end_ip,
        visited_containers,
        outer_queue,
        cpool_in,
        mut boolean,
    } = args;
    if visited_containers.contains(&ip_in) {
        return None;
    }
    visited_containers.push(ip_in);
    let mut outer_queue = outer_queue;
    let is_root = match boolean.as_deref_mut() {
        Some(ctx) => {
            let root = !ctx.root_started;
            ctx.root_started = true;
            root
        }
        None => false,
    };
    let mut cpool = cpool_in;
    let mut entry: Option<i64> = None;
    let mut jump_queue: VecDeque<PendingRead> = VecDeque::new();
    jump_queue.push_back((ip_in, boolean.as_ref().map(|_| Vec::new())));
    'main: loop {
        while let Some((mut ip, mut boolean_stack)) = jump_queue.pop_front() {
            if ip < start_ip {
                continue;
            }
            if end_ip != -1 && ip >= end_ip {
                if let Some(queue) = &mut outer_queue {
                    queue.push_back((ip, boolean_stack));
                } else if boolean.is_some() && !is_root {
                    // A revisit from another container may
                    // reveal a successor beyond that
                    // container; read it with the outer
                    // script's limit (Java comment).
                    if let Some(ctx) = boolean.as_deref_mut() {
                        ctx.root_pending.push((ip, boolean_stack));
                    }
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
                if !first_read && boolean.is_none() {
                    break;
                }
                if boolean.is_some() {
                    let is_unsupported = {
                        let action = actions.get(&ip).map(|a| &**a);
                        action.is_some_and(|action| {
                            store_size(action).is_some() || is_skip_next_action(action.as_any())
                        })
                    };
                    if is_unsupported {
                        if let Some(ctx) = boolean.as_deref_mut() {
                            ctx.unsupported = true;
                        }
                        return entry;
                    }
                    let stack_in = boolean_stack.take().unwrap_or_default();
                    let merged = match boolean.as_deref_mut() {
                        Some(ctx) => ctx.merge(ip, stack_in),
                        None => Some(stack_in),
                    };
                    let Some(mut merged) = merged else {
                        break;
                    };
                    if let Some(action) = actions.get(&ip).map(|a| &**a) {
                        update_read_booleans(action, &mut merged);
                    }
                    boolean_stack = Some(merged);
                }
                let action_len = if first_read {
                    actions
                        .get(&ip)
                        .map_or(0, |action| i64::from(action.get_total_action_length()))
                } else {
                    next_offsets.get(&ip).copied().unwrap_or(ip) - ip
                };
                if first_read {
                    next_offsets.insert(ip, ip + action_len);
                    if let Some(action) = actions.get_mut(&ip) {
                        action.set_address(ip);
                    }
                }
                let Some(action) = actions.get(&ip) else {
                    break;
                };
                let is_exit = action.action_is_exit();
                let classified = classify(action.as_ref(), ip, action_len);
                let mut current_len = action_len;
                let mut break_outer = false;
                match classified {
                    Classified::Push => {
                        if first_read
                            && let Some(pool) = &cpool
                            && let Some(push) = actions
                                .get_mut(&ip)
                                .and_then(|action| action.as_any_mut().downcast_mut::<ActionPush>())
                        {
                            push.constant_pool = Some(std::rc::Rc::from(pool.clone()));
                        }
                    }
                    Classified::Pool(pool) => {
                        cpool = Some(pool);
                    }
                    Classified::If(next_ip) => {
                        if boolean.is_some() {
                            let condition = match boolean_stack.as_mut() {
                                Some(stack) => pop_read_boolean(stack),
                                None => None,
                            };
                            if condition != Some(false) && next_ip >= 0 {
                                jump_queue.push_back((next_ip, boolean_stack.clone()));
                            }
                            if condition == Some(true) {
                                break_outer = true;
                            }
                        } else if next_ip >= 0 {
                            jump_queue.push_back((next_ip, None));
                        }
                    }
                    Classified::Jump(next_ip) => {
                        if next_ip >= 0 {
                            jump_queue.push_back((next_ip, boolean_stack.clone()));
                        }
                        break_outer = true;
                    }
                    Classified::Container(sizes, try_outer) => {
                        for size in sizes {
                            if size != 0 {
                                let inner_start = ip + current_len;
                                let inner_end = ip + current_len + size;
                                if try_outer {
                                    let mut sub_queue: VecDeque<PendingRead> = VecDeque::new();
                                    read_at_pos(ReadAtPosArgs {
                                        sis,
                                        version,
                                        actions,
                                        next_offsets,
                                        ip_in: inner_start,
                                        start_ip,
                                        end_ip: inner_end,
                                        visited_containers,
                                        outer_queue: Some(&mut sub_queue),
                                        cpool_in: cpool.clone(),
                                        boolean: boolean.as_deref_mut(),
                                    });
                                    jump_queue.extend(sub_queue);
                                } else {
                                    read_at_pos(ReadAtPosArgs {
                                        sis,
                                        version,
                                        actions,
                                        next_offsets,
                                        ip_in: inner_start,
                                        start_ip,
                                        end_ip: inner_end,
                                        visited_containers,
                                        outer_queue: None,
                                        cpool_in: cpool.clone(),
                                        boolean: boolean.as_deref_mut(),
                                    });
                                }
                                if boolean.as_ref().is_some_and(|ctx| ctx.unsupported) {
                                    return entry;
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
        if is_root {
            let drained: Vec<PendingRead> = match boolean.as_deref_mut() {
                Some(ctx) => std::mem::take(&mut ctx.root_pending),
                None => Vec::new(),
            };
            if drained.is_empty() {
                break 'main;
            }
            jump_queue.extend(drained);
            continue 'main;
        }
        break 'main;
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
