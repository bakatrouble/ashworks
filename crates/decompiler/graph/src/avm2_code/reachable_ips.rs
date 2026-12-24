// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the `AVM2Code` static reachability
//! helpers (`getReachableIps`, `isDirectAncestor`,
//! `getPreviousReachableIps`) operating on
//! `visitCode` predecessor maps / graph sources.

use std::collections::{HashMap, HashSet};

use crate::graph_source::GraphSource;

use super::Avm2Code;

impl Avm2Code {
    /// Java static `getReachableIps(code, ip, reachable)`.
    pub fn get_reachable_ips(code: &dyn GraphSource, ip: i32, reachable: &mut Vec<i32>) {
        let mut ip = ip;
        loop {
            if reachable.contains(&ip) {
                return;
            }
            reachable.push(ip);
            let Ok(ins) = code.try_get(ip) else {
                return;
            };
            if ins.is_jump() || ins.is_branch() {
                let branches = ins.get_branches(code);
                for branch in branches.iter().skip(1) {
                    Self::get_reachable_ips(code, *branch, reachable);
                }
                let Some(first) = branches.first().copied() else {
                    return;
                };
                ip = first;
            } else {
                ip += 1;
            }
            if ip >= code.size() {
                break;
            }
        }
    }

    /// Java static `isDirectAncestor(currentIp, ancestor, refs)`.
    #[must_use]
    pub fn is_direct_ancestor(
        current_ip: i32,
        ancestor: i32,
        refs: &HashMap<i32, Vec<i32>>,
    ) -> bool {
        Self::is_direct_ancestor_visited(current_ip, ancestor, refs, &mut Vec::new())
    }

    /// Java private `isDirectAncestor` with visited list.
    fn is_direct_ancestor_visited(
        mut current_ip: i32,
        ancestor: i32,
        refs: &HashMap<i32, Vec<i32>>,
        visited: &mut Vec<i32>,
    ) -> bool {
        if current_ip == -1 {
            return true;
        }
        loop {
            if current_ip == ancestor {
                return true;
            }
            if current_ip == 0 {
                return false;
            }
            if visited.contains(&current_ip) {
                return true;
            }
            visited.push(current_ip);
            if let Some(current_refs) = refs.get(&current_ip)
                && !current_refs.is_empty()
            {
                for refer in current_refs.iter().skip(1) {
                    if !Self::is_direct_ancestor_visited(*refer, ancestor, refs, visited) {
                        return false;
                    }
                }
                current_ip = current_refs[0];
                // Java do-while condition after `continue`.
                if current_ip < 0 {
                    break;
                }
                continue;
            }
            current_ip -= 1;
            if current_ip < 0 {
                break;
            }
        }
        false
    }

    /// Java static `getPreviousReachableIps`.
    pub fn get_previous_reachable_ips(
        current_ip: i32,
        refs: &HashMap<i32, Vec<i32>>,
        reachable: &mut HashSet<i32>,
        visited: &mut HashSet<i32>,
    ) -> bool {
        let mut current_ip = current_ip;
        loop {
            if visited.contains(&current_ip) {
                return false;
            }
            reachable.insert(current_ip);
            visited.insert(current_ip);
            if let Some(current_refs) = refs.get(&current_ip)
                && !current_refs.is_empty()
            {
                if current_refs.len() == 1 {
                    current_ip = current_refs[0];
                    // Java do-while condition after `continue`.
                    if current_ip < 0 {
                        break;
                    }
                    continue;
                }
                let mut r = false;
                for refer in current_refs {
                    let mut nr: HashSet<i32> = HashSet::new();
                    let v = Self::get_previous_reachable_ips(*refer, refs, &mut nr, visited);
                    if !v || nr.contains(&0) {
                        reachable.extend(nr);
                    }
                    r = r || v;
                }
                return r;
            }
            current_ip -= 1;
            if current_ip < 0 {
                break;
            }
        }
        true
    }
}
