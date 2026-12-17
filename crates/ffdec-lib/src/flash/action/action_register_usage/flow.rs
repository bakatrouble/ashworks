// SPDX-License-Identifier: LGPL-3.0-or-later
//! Control-flow graph construction for
//! `ActionRegisterUsage` (split for the layout
//! gate): nodes, try regions and the block walk.

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;

use super::super::action_graph_source::ActionGraphSource;
use super::super::swf4::ActionPop;
use super::super::swf4::push::ActionPush;
use super::super::swf5::field::ActionDefineFunction;
use super::super::swf5::field_with::ActionWith;
use super::super::swf5::register::ActionStoreRegister;
use super::super::swf7::field::ActionDefineFunction2;
use super::super::swf7::{ActionThrow, ActionTry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SectionKind {
    Try,
    Catch,
    Finally,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Section {
    pub(super) region: usize,
    pub(super) kind: SectionKind,
}

#[derive(Debug)]
pub(super) struct Node {
    pub(super) ip: i32,
    pub(super) action: Option<Rc<dyn GraphSourceItem>>,
    pub(super) written_register: i32,
    pub(super) barrier: bool,
    pub(super) sections: Vec<Section>,
    pub(super) normal_next: Option<usize>,
    pub(super) next: Vec<usize>,
}

impl Node {
    fn new(ip: i32) -> Self {
        Self {
            ip,
            action: None,
            written_register: -1,
            barrier: false,
            sections: Vec::new(),
            normal_next: None,
            next: Vec::new(),
        }
    }

    pub(super) fn add_next(&mut self, target: usize) {
        if !self.next.contains(&target) {
            self.next.push(target);
        }
    }
}

#[derive(Debug)]
pub(super) struct TryRegion {
    start: i32,
    end: i32,
    catch_entry: Option<usize>,
    finally_entry: Option<usize>,
    finally_end: Option<usize>,
    try_end: i32,
    catch_end: i32,
    body_exit: Option<usize>,
}

impl TryRegion {
    fn contains(&self, nodes: &[Node], target: usize) -> bool {
        Some(target) == self.catch_entry
            || Some(target) == self.finally_entry
            || (nodes[target].ip > self.start && nodes[target].ip < self.end)
    }
}

pub(super) struct Flow {
    by_ip: HashMap<i32, usize>,
    pub(super) nodes: Vec<Node>,
    regions: Vec<TryRegion>,
    exit: usize,
    unknown: usize,
}

impl Flow {
    pub(super) fn new(code_size: i32) -> Self {
        let mut flow = Self {
            by_ip: HashMap::new(),
            nodes: Vec::new(),
            regions: Vec::new(),
            exit: 0,
            unknown: 0,
        };
        flow.exit = flow.new_node(code_size);
        flow.unknown = flow.new_node(-1);
        flow.nodes[flow.unknown].barrier = true;
        flow
    }

    fn new_node(&mut self, ip: i32) -> usize {
        self.nodes.push(Node::new(ip));
        self.nodes.len() - 1
    }

    fn node(&mut self, ip: i32) -> usize {
        if let Some(index) = self.by_ip.get(&ip) {
            return *index;
        }
        let index = self.new_node(ip);
        self.by_ip.insert(ip, index);
        index
    }

    fn target(&self, ip: i32, code_size: i32) -> usize {
        if ip == code_size {
            return self.exit;
        }
        match self.by_ip.get(&ip) {
            Some(index) if self.nodes[*index].action.is_some() => *index,
            _ => self.unknown,
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java Flow.block signature"
    )]
    fn block(
        &mut self,
        code: &ActionGraphSource,
        start: i32,
        end: i32,
        sections: &[Section],
        continuation: usize,
    ) -> usize {
        let mut ip = start;
        while ip < end {
            let index = self.node(ip);
            let action = code.get(ip);
            self.nodes[index].action = Some(action.clone());
            self.nodes[index].sections = sections.to_vec();
            let mut next_ip = ip + 1;
            let ignored = action.is_ignored();
            if !ignored && let Some((header, sizes)) = action.container_window() {
                let mut address = action.get_address() + header;
                let mut boundaries = vec![code.adr2pos(address)];
                for size in &sizes {
                    address += size;
                    boundaries.push(code.adr2pos(address));
                }
                next_ip = *boundaries.last().unwrap_or(&ip);
                if next_ip <= ip || next_ip > end {
                    self.nodes[index].barrier = true;
                    self.nodes[index].normal_next = Some(continuation);
                    break;
                }
                let after = if next_ip == end {
                    continuation
                } else {
                    self.node(next_ip)
                };
                let any = action.source_as_any();
                if any.downcast_ref::<ActionWith>().is_some() {
                    let normal = self.block(code, boundaries[0], next_ip, sections, after);
                    self.nodes[index].normal_next = Some(normal);
                } else if let Some(try_action) = any.downcast_ref::<ActionTry>() {
                    let normal = self.block_try(
                        code,
                        index,
                        try_action,
                        &boundaries,
                        sections,
                        after,
                        next_ip,
                    );
                    self.nodes[index].normal_next = Some(normal);
                } else {
                    self.nodes[index].normal_next = Some(after);
                    self.nodes[index].barrier =
                        any.downcast_ref::<ActionDefineFunction>().is_none()
                            && any.downcast_ref::<ActionDefineFunction2>().is_none();
                }
            } else {
                let normal = if next_ip == end {
                    continuation
                } else {
                    self.node(next_ip)
                };
                self.nodes[index].normal_next = Some(normal);
                if !ignored
                    && let Some(store) =
                        action.source_as_any().downcast_ref::<ActionStoreRegister>()
                {
                    self.nodes[index].written_register = store.register_number;
                }
            }
            ip = next_ip;
        }
        if start == end {
            continuation
        } else {
            self.node(start)
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java Flow.block try-region build"
    )]
    #[allow(
        clippy::too_many_lines,
        reason = "Java try-region build ported as written"
    )]
    fn block_try(
        &mut self,
        code: &ActionGraphSource,
        container_index: usize,
        try_action: &ActionTry,
        boundaries: &[i32],
        sections: &[Section],
        after: usize,
        next_ip: i32,
    ) -> usize {
        let region_index = self.regions.len();
        let try_end = boundaries[1];
        let catch_end = if try_action.catch_block_flag {
            boundaries[2]
        } else {
            try_end
        };
        self.regions.push(TryRegion {
            start: self.nodes[container_index].ip,
            end: next_ip,
            catch_entry: None,
            finally_entry: None,
            finally_end: None,
            try_end,
            catch_end,
            body_exit: None,
        });
        let mut body_exit = after;
        if try_action.finally_block_flag {
            let final_section = if try_action.catch_block_flag { 2 } else { 1 };
            let finally_entry = self.new_node(boundaries[final_section]);
            let finally_end = self.new_node(next_ip);
            self.nodes[finally_end].add_next(after);
            let mut fin_sections = sections.to_vec();
            fin_sections.push(Section {
                region: region_index,
                kind: SectionKind::Finally,
            });
            let final_body = self.block(
                code,
                boundaries[final_section],
                next_ip,
                &fin_sections,
                finally_end,
            );
            self.nodes[finally_entry].add_next(final_body);
            body_exit = finally_entry;
            self.regions[region_index].finally_entry = Some(finally_entry);
            self.regions[region_index].finally_end = Some(finally_end);
        }
        self.regions[region_index].body_exit = Some(body_exit);
        if try_action.catch_block_flag {
            let catch_entry = self.new_node(boundaries[1]);
            if try_action.catch_in_register_flag {
                let try_rc = self.nodes[container_index].action.clone();
                self.nodes[catch_entry].action = try_rc;
                self.nodes[catch_entry].written_register = try_action.catch_register;
            }
            let mut catch_sections = sections.to_vec();
            catch_sections.push(Section {
                region: region_index,
                kind: SectionKind::Catch,
            });
            let catch_body = self.block(
                code,
                boundaries[1],
                boundaries[2],
                &catch_sections,
                body_exit,
            );
            self.nodes[catch_entry].add_next(catch_body);
            self.regions[region_index].catch_entry = Some(catch_entry);
        }
        let mut try_sections = sections.to_vec();
        try_sections.push(Section {
            region: region_index,
            kind: SectionKind::Try,
        });
        self.block(code, boundaries[0], boundaries[1], &try_sections, body_exit)
    }

    fn transfer(&mut self, source: usize, target: usize) -> usize {
        let sections = self.nodes[source].sections.clone();
        let mut result = target;
        for section in &sections {
            let region = &self.regions[section.region];
            if section.kind != SectionKind::Finally
                && region.finally_entry.is_some()
                && !region.contains(&self.nodes, target)
            {
                let finally_end = region.finally_end.unwrap_or(result);
                let finally_entry = region.finally_entry.unwrap_or(result);
                self.nodes[finally_end].add_next(result);
                result = finally_entry;
            }
        }
        result
    }

    fn branch_target(&mut self, source: usize, ip: i32, code_size: i32) -> usize {
        let sections = self.nodes[source].sections.clone();
        for section in sections.iter().rev() {
            let region = &self.regions[section.region];
            if (section.kind == SectionKind::Try && ip == region.try_end)
                || (section.kind == SectionKind::Catch && ip == region.catch_end)
            {
                let body_exit = region.body_exit.unwrap_or(self.unknown);
                return self.transfer(source, body_exit);
            }
            if section.kind == SectionKind::Finally && ip == region.end {
                let finally_end = region.finally_end.unwrap_or(self.unknown);
                return self.transfer(source, finally_end);
            }
        }
        let target = self.target(ip, code_size);
        self.transfer(source, target)
    }

    fn exception_target(&mut self, source: usize) -> usize {
        let sections = self.nodes[source].sections.clone();
        for section in sections.iter().rev() {
            if section.kind == SectionKind::Try
                && let Some(catch_entry) = self.regions[section.region].catch_entry
            {
                return self.transfer(source, catch_entry);
            }
        }
        let exit = self.exit;
        self.transfer(source, exit)
    }

    pub(super) fn build(&mut self, code: &ActionGraphSource, start_ip: i32) -> usize {
        let code_size = code.size();
        let entry = self.block(code, start_ip, code_size, &[], self.exit);
        let snapshot: Vec<usize> = self.by_ip.values().copied().collect();
        for index in snapshot {
            let Some(action) = self.nodes[index].action.clone() else {
                self.nodes[index].barrier = true;
                continue;
            };
            let any = action.source_as_any();
            if action.is_ignored() {
                if let Some(normal) = self.nodes[index].normal_next {
                    self.nodes[index].add_next(normal);
                }
            } else if any.downcast_ref::<ActionThrow>().is_some() {
                let target = self.exception_target(index);
                self.nodes[index].add_next(target);
            } else if action.is_exit() {
                let exit = self.exit;
                let target = self.transfer(index, exit);
                self.nodes[index].add_next(target);
            } else {
                let is_jump = action.is_jump();
                let is_branch = action.is_branch();
                if is_jump || is_branch {
                    for target_ip in action.get_branches(code) {
                        let target = self.branch_target(index, target_ip, code_size);
                        self.nodes[index].add_next(target);
                    }
                } else if let Some(normal) = self.nodes[index].normal_next {
                    self.nodes[index].add_next(normal);
                }
                let may_throw = any.downcast_ref::<ActionStoreRegister>().is_none()
                    && any.downcast_ref::<ActionPush>().is_none()
                    && any.downcast_ref::<ActionPop>().is_none()
                    && !is_jump
                    && !is_branch
                    && !self.nodes[index].sections.is_empty();
                if may_throw {
                    let target = self.exception_target(index);
                    self.nodes[index].add_next(target);
                }
            }
        }
        entry
    }
}
