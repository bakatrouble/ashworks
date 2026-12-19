// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `com.jpexs.decompiler.graph.GraphSource`:
//! `visitCode` reachability over the source items and the
//! address<->position conversions.
//!
//! `translatePart` lands with the `Graph` slice (it needs the
//! `Graph` type); the `Action`/container special case in Java
//! `visitCode` is reached through
//! [`GraphSourceItem::container_window`] (see file map, PARTIAL).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part_change_exception::GraphPartChangeException;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;

/// Typed graph-source access failure (FLEX-240;
/// Java `get`/`pos2adr` throw
/// `IndexOutOfBoundsException`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GraphSourceError {
    /// Position outside `0..size`.
    #[error("graph source position {pos} out of range")]
    PositionOutOfRange {
        /// Offending position.
        pos: i32,
    },
}

/// Graph source (Java abstract class `GraphSource`).
pub trait GraphSource {
    /// Start IP (Java `startIp`).
    fn start_ip(&self) -> i32;
    /// Sets the start IP (Java `startIp` field).
    fn set_start_ip(&mut self, ip: i32);

    /// Size of the graph source (Java `size()`).
    fn size(&self) -> i32;
    /// Item at position `pos` (Java `get(int)`).
    ///
    /// Panics out of range like Java's
    /// `IndexOutOfBoundsException` (documented
    /// invariant; see the FLEX-240 inventory). Callers
    /// that take positions from untrusted/input paths
    /// should prefer [`GraphSource::try_get`].
    fn get(&self, pos: i32) -> Rc<dyn GraphSourceItem>;

    /// Item at position `pos`, typed (FLEX-240).
    /// The default bounds-checks against [`Self::size`]
    /// before delegating to [`Self::get`]; impls whose
    /// storage bounds differ from `size` override it.
    fn try_get(&self, pos: i32) -> Result<Rc<dyn GraphSourceItem>, GraphSourceError> {
        if pos < 0 || pos >= self.size() {
            return Err(GraphSourceError::PositionOutOfRange { pos });
        }
        Ok(self.get(pos))
    }

    /// Converts position to address, typed (FLEX-240).
    /// The default bounds-checks against [`Self::size`]
    /// before delegating to [`Self::pos2adr`].
    fn try_pos2adr(&self, pos: i32) -> Result<i64, GraphSourceError> {
        if pos < 0 || pos >= self.size() {
            return Err(GraphSourceError::PositionOutOfRange { pos });
        }
        Ok(self.pos2adr(pos))
    }
    /// Whether the source is empty (Java `isEmpty()`).
    fn is_empty(&self) -> bool;

    /// Important addresses (Java `getImportantAddresses()`).
    fn get_important_addresses(&self) -> HashSet<i64>;
    /// Instruction at `pos` as string (Java `insToString(int)`).
    fn ins_to_string(&self, pos: i32) -> String;

    /// Converts address to position (Java `adr2pos(long)`).
    fn adr2pos(&self, adr: i64) -> i32;
    /// Converts address to position, optionally nearest (Java
    /// `adr2pos(long, boolean)`).
    fn adr2pos_nearest(&self, adr: i64, nearest: bool) -> i32;
    /// Converts position to address (Java `pos2adr(int)`).
    fn pos2adr(&self, pos: i32) -> i64;

    /// Translates the source range `start..=end` of `part` into
    /// target items appended to `output` (Java abstract
    /// `translatePart`). Implementations land with the flash
    /// pipeline slices; `local_data` is the shared cell also
    /// held by the `TranslateStack` (Java passes one aliased
    /// object).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the 10-argument Java translatePart"
    )]
    fn translate_part(
        &self,
        output: &mut Vec<Box<dyn GraphTargetItem>>,
        graph: &Graph,
        part: &GraphPartRef,
        local_data: &Rc<RefCell<dyn BaseLocalData>>,
        stack: &mut TranslateStack,
        start: i32,
        end: i32,
        static_operation: i32,
        path: Option<&str>,
    ) -> Result<(), GraphPartChangeException>;

    /// Address after the code (Java `getAddressAfterCode()`).
    fn get_address_after_code(&self) -> i64 {
        if self.is_empty() {
            return 0;
        }
        let last = self.size() - 1;
        self.pos2adr(last) + i64::from(self.get(last).get_bytes_length())
    }

    /// Converts position to address, allowing the after-code
    /// position (Java `pos2adr(int, boolean)`, final in Java).
    fn pos2adr_allow(&self, pos: i32, allow_pos_after_code: bool) -> i64 {
        if pos == self.size() && allow_pos_after_code {
            return self.get_address_after_code();
        }
        self.pos2adr(pos)
    }

    /// Visits the code, returning per-position predecessor IPs
    /// (Java `visitCode`). Delegates to the free [`visit_code`]
    /// function (trait-object callers use that directly).
    fn visit_code(&self, alternate_entries: &[i32]) -> HashMap<i32, Vec<i32>>
    where
        Self: Sized,
    {
        visit_code(self as &dyn GraphSource, alternate_entries)
    }
}

/// Visits the code, returning per-position predecessor IPs
/// (Java `GraphSource.visitCode`). Alternate entries are queued
/// with negative synthetic predecessor ids `-1, -2, ...` after
/// the start window's `0`.
pub fn visit_code(code: &dyn GraphSource, alternate_entries: &[i32]) -> HashMap<i32, Vec<i32>> {
    #[derive(Debug)]
    struct Window {
        ip: i32,
        last_ip: i32,
        end_ip: i32,
    }

    let mut refs: HashMap<i32, Vec<i32>> = HashMap::new();
    for i in 0..code.size() {
        refs.insert(i, Vec::new());
    }
    let mut queue: VecDeque<Window> = VecDeque::new();
    queue.push_back(Window {
        ip: code.start_ip(),
        last_ip: 0,
        end_ip: -1,
    });
    let mut pos = 0;
    for entry in alternate_entries {
        pos += 1;
        queue.push_back(Window {
            ip: *entry,
            last_ip: -pos,
            end_ip: -1,
        });
    }

    while let Some(window) = queue.pop_front() {
        let mut ip = window.ip;
        let mut last_ip = window.last_ip;
        let end_ip = window.end_ip;
        while (end_ip == -1 || ip < end_ip) && ip < code.size() {
            if ip < 0 {
                break;
            }
            let entry = refs.entry(ip).or_default();
            entry.push(last_ip);
            let revisit = entry.len() > 1;
            last_ip = ip;
            if revisit {
                break;
            }
            // FLEX-240: typed access; an out-of-range
            // `ip` ends this window instead of panicking
            // (the loop guard already bounds `ip`, so
            // this is defence in depth for alternate
            // entries).
            let Ok(ins) = code.try_get(ip) else {
                break;
            };
            if ins.is_ignored() {
                ip += 1;
                continue;
            }
            if ins.is_exit() {
                break;
            }
            if let Some((header, sizes)) = ins.container_window() {
                let mut end_addr = ins.get_address() + header;
                for size in &sizes {
                    if *size != 0 {
                        queue.push_back(Window {
                            ip: code.adr2pos(end_addr),
                            last_ip: ip,
                            end_ip: code.adr2pos(end_addr + size),
                        });
                    }
                    end_addr += size;
                }
                ip = code.adr2pos(end_addr);
                continue;
            }
            if ins.is_branch() || ins.is_jump() {
                for b in ins.get_branches(code) {
                    if b >= 0 {
                        queue.push_back(Window {
                            ip: b,
                            last_ip: ip,
                            end_ip,
                        });
                    }
                }
                break;
            }
            ip += 1;
        }
    }
    refs
}
