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
use crate::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::field::ActionConstantPool;

use super::boolean_context::{BooleanReadContext, PendingRead};
use crate::flash::action::swf7::try_action::ActionTry;
use crate::flash::swf_input_stream::SwfInputStream;

use crate::flash::action::special::ActionDeobfuscateJump;

mod read_at_pos;

/// Container helpers (defined in `graph::action_list_fix`
/// with the action-list fixup passes); re-exported here
/// for the existing `reader::list::` paths.
pub(crate) use crate::graph::container_helpers::{
    container_sizes, header_len, is_jump_action, set_container_size,
};

use read_at_pos::{ReadInnerInputs, ReadInnerOutcome, ReadInnerOutputs, read_at_pos_scan};

type ActionBox = Box<dyn Action>;

pub(crate) fn is_try(action: &dyn Action) -> bool {
    action.as_any().downcast_ref::<ActionTry>().is_some()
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

/// Read-only-bounds inputs of [`read_at_pos`]; the
/// stream itself is advanced in place.
pub(crate) struct ReadAtPosInputs<'a, 'b> {
    pub sis: &'a mut SwfInputStream<'b>,
    pub version: i32,
    pub ip_in: i64,
    pub start_ip: i64,
    pub end_ip: i64,
}

/// Mutable outputs of [`read_at_pos`].
pub(crate) struct ReadAtPosOutputs<'a> {
    pub actions: &'a mut BTreeMap<i64, ActionBox>,
    pub next_offsets: &'a mut HashMap<i64, i64>,
    pub visited_containers: &'a mut Vec<i64>,
    pub outer_queue: Option<&'a mut VecDeque<PendingRead>>,
    pub cpool_in: Option<Vec<String>>,
    pub boolean: Option<&'a mut BooleanReadContext>,
}

/// Queue-driven reader (Java `readActionListAtPos`
/// with the boolean-context variant when
/// `boolean` is present). Returns the entry
/// action address.
pub(crate) fn read_at_pos(inputs: ReadAtPosInputs, outputs: ReadAtPosOutputs) -> Option<i64> {
    let ReadAtPosInputs {
        sis,
        version,
        ip_in,
        start_ip,
        end_ip,
    } = inputs;
    let ReadAtPosOutputs {
        actions,
        next_offsets,
        visited_containers,
        outer_queue,
        cpool_in,
        mut boolean,
    } = outputs;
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
    let mut jump_queue: VecDeque<PendingRead> = VecDeque::new();
    jump_queue.push_back((ip_in, boolean.as_ref().map(|_| Vec::new())));
    let mut inputs = ReadInnerInputs {
        sis,
        version,
        start_ip,
        end_ip,
    };
    let mut outputs = ReadInnerOutputs {
        actions,
        next_offsets,
        visited_containers,
        boolean: &mut boolean,
        cpool: cpool_in,
        entry: None,
        jump_queue: &mut jump_queue,
    };
    'main: loop {
        while let Some((ip, boolean_stack)) = outputs.jump_queue.pop_front() {
            if ip < start_ip {
                continue;
            }
            if end_ip != -1 && ip >= end_ip {
                if let Some(queue) = &mut outer_queue {
                    queue.push_back((ip, boolean_stack));
                } else if outputs.boolean.is_some() && !is_root {
                    // A revisit from another container may
                    // reveal a successor beyond that
                    // container; read it with the outer
                    // script's limit (Java comment).
                    if let Some(ctx) = outputs.boolean.as_deref_mut() {
                        ctx.root_pending.push((ip, boolean_stack));
                    }
                }
                continue;
            }
            if read_at_pos_scan(&mut inputs, &mut outputs, ip, boolean_stack)
                == ReadInnerOutcome::ReturnEntry
            {
                return outputs.entry;
            }
        }
        if is_root {
            let drained: Vec<PendingRead> = match outputs.boolean.as_deref_mut() {
                Some(ctx) => std::mem::take(&mut ctx.root_pending),
                None => Vec::new(),
            };
            if drained.is_empty() {
                break 'main;
            }
            outputs.jump_queue.extend(drained);
            continue 'main;
        }
        break 'main;
    }
    outputs.entry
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
