// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `ActionListReader.fixConstantPools` port:
//! walks the (address-indexed) action list propagating
//! constant pools to pool-aware pushes.
//!
//! Documented deviations: the pool-aware set is
//! `ActionPush` (the only ported `ConstantPoolAwareAction`
//! implementor; stamped through the trait)
//! implementor); listener progress callbacks dropped.

use std::collections::{HashMap, VecDeque};

use crate::flash::action::action::Action;
use crate::flash::action::constant_pool_aware_action::{
    ConstantPoolAwareAction, is_constant_pool_aware,
};
use crate::flash::action::swf4::push::ActionPush;
use crate::flash::action::swf5::field::ActionConstantPool;

use super::list::{container_sizes, is_jump_action, is_try, jump_offset_of};
use crate::flash::action::swf4::jump_if::ActionIf;

type ActionBox = Box<dyn Action>;

enum Act {
    Push,
    Pool(Vec<String>),
    If(i64),
    Jump(i64),
    Container(Vec<i64>, bool),
    Other,
}

/// Java `fixConstantPools(List, ActionList)` entry:
/// returns whether anything changed.
#[must_use]
pub fn fix_constant_pools(actions: &mut [ActionBox]) -> bool {
    if actions.is_empty() {
        return false;
    }
    let end_ip = actions[actions.len() - 1].get_address();
    let mut by_address: HashMap<i64, usize> = HashMap::new();
    for (index, action) in actions.iter().enumerate() {
        by_address.entry(action.get_address()).or_insert(index);
    }
    let start_ip = actions[0].get_address();
    let mut visited_map: HashMap<i64, usize> = HashMap::new();
    let mut visited_containers: Vec<i64> = Vec::new();
    walk(WalkArgs {
        actions,
        by_address: &by_address,
        ip_in: start_ip,
        start_ip,
        end_ip,
        cpool_in: None,
        visited_map: &mut visited_map,
        visited_containers: &mut visited_containers,
    })
}

/// Arguments for [`walk`].
struct WalkArgs<'a1, 'a2, 'a3, 'a4> {
    pub actions: &'a1 mut [ActionBox],
    pub by_address: &'a2 HashMap<i64, usize>,
    pub ip_in: i64,
    pub start_ip: i64,
    pub end_ip: i64,
    pub cpool_in: Option<Vec<String>>,
    pub visited_map: &'a3 mut HashMap<i64, usize>,
    pub visited_containers: &'a4 mut Vec<i64>,
}

/// Seed queues for [`walk`].
struct PoolWalkSeed {
    jump_queue: VecDeque<i64>,
    pool_queue: VecDeque<Option<Vec<String>>>,
}

/// Seed phase of [`walk`]: marks the container visited
/// and queues its start ip; `None` if already visited.
fn seed_pool_walk(
    ip_in: i64,
    cpool_in: Option<Vec<String>>,
    visited_containers: &mut Vec<i64>,
) -> Option<PoolWalkSeed> {
    if visited_containers.contains(&ip_in) {
        return None;
    }
    visited_containers.push(ip_in);
    let mut jump_queue: VecDeque<i64> = VecDeque::new();
    let mut pool_queue: VecDeque<Option<Vec<String>>> = VecDeque::new();
    jump_queue.push_back(ip_in);
    pool_queue.push_back(cpool_in);
    Some(PoolWalkSeed {
        jump_queue,
        pool_queue,
    })
}

/// Classification phase of [`walk`] (Java else-if chain).
fn classify_pool_action(action: &dyn Action, ip: i64, action_len: i64) -> Act {
    if is_constant_pool_aware(action.as_any()) {
        Act::Push
    } else if let Some(pool_action) = action.as_any().downcast_ref::<ActionConstantPool>() {
        Act::Pool(pool_action.constant_pool.clone())
    } else if action.as_any().downcast_ref::<ActionIf>().is_some() {
        Act::If(ip + action_len + jump_offset_of(action))
    } else if is_jump_action(action) {
        Act::Jump(ip + action_len + jump_offset_of(action))
    } else if let Some(sizes) = container_sizes(action) {
        Act::Container(sizes, is_try(action))
    } else {
        Act::Other
    }
}

fn walk(args: WalkArgs<'_, '_, '_, '_>) -> bool {
    let WalkArgs {
        actions,
        by_address,
        ip_in,
        start_ip,
        end_ip,
        cpool_in,
        visited_map,
        visited_containers,
    } = args;
    let Some(seed) = seed_pool_walk(ip_in, cpool_in, visited_containers) else {
        return false;
    };
    let mut cpool: Option<Vec<String>>;
    let mut jump_queue = seed.jump_queue;
    let mut pool_queue = seed.pool_queue;
    let mut ret = false;
    while let Some(mut ip) = jump_queue.pop_front() {
        cpool = pool_queue.pop_front().flatten();
        if ip < start_ip {
            continue;
        }
        while end_ip == -1 || end_ip > ip {
            let Some(index) = by_address.get(&ip).copied() else {
                break;
            };
            let action_len = i64::from(actions[index].get_total_action_length());
            if visited_map.contains_key(&ip) {
                break;
            }
            visited_map.insert(ip, index);
            if actions[index].get_address() != ip {
                actions[index].set_address(ip);
                ret = true;
            }
            // Classify before mutating (Java else-if).
            let act = classify_pool_action(actions[index].as_ref(), ip, action_len);
            let mut current_len = action_len;
            let mut break_inner = false;
            match act {
                Act::Push => {
                    if let Some(pool) = &cpool
                        && let Some(push) = actions[index].as_any_mut().downcast_mut::<ActionPush>()
                        && push.get_constant_pool() != Some(pool.as_slice())
                    {
                        push.set_constant_pool(pool.clone());
                        if !pool.is_empty() {
                            ret = true;
                        }
                    }
                }
                Act::Pool(pool) => {
                    cpool = Some(pool);
                }
                Act::If(next_ip) => {
                    if next_ip >= 0 {
                        jump_queue.push_back(next_ip);
                        pool_queue.push_back(cpool.clone());
                    }
                }
                Act::Jump(next_ip) => {
                    if next_ip >= 0 {
                        jump_queue.push_back(next_ip);
                        pool_queue.push_back(cpool.clone());
                    }
                    break_inner = true;
                }
                Act::Container(sizes, try_outer) => {
                    let _ = try_outer;
                    for size in sizes {
                        if size != 0 {
                            let inner_start = ip + current_len;
                            let inner_end = ip + current_len + size;
                            let changed = walk(WalkArgs {
                                actions,
                                by_address,
                                ip_in: inner_start,
                                start_ip,
                                end_ip: inner_end,
                                cpool_in: cpool.clone(),
                                visited_map,
                                visited_containers,
                            });
                            ret |= changed;
                            current_len += size;
                        }
                    }
                }
                Act::Other => {}
            }
            if break_inner {
                break;
            }
            ip += current_len;
            if actions[index].action_is_exit() {
                break;
            }
        }
    }
    ret
}
