//! Readiness gates and the `nextSource` wave picker for the ticket
//! simulation (`super::sim`): `check`/`checkInheritance`/
//! `checkDeep` workflow+typeInfo gates with cached check bits, and
//! the tiered ready-source selection with its budget cap.

use std::collections::HashSet;

use super::sim::{A2, A3, A4, Dep, GEN, NodeKind, P2, TicketSim, bit, has_ext};

impl TicketSim {
    fn workflow_ge(&self, dep: Dep, stage: u8) -> bool {
        match dep {
            Dep::Unresolved | Dep::Player | Dep::Watcher => true,
            Dep::Node(target) => self.nodes[target].stage >= stage,
        }
    }

    fn typeinfo_of(&self, dep: Dep) -> bool {
        match dep {
            Dep::Unresolved | Dep::Player | Dep::Watcher => true,
            Dep::Node(target) => self.nodes[target].typeinfo,
        }
    }

    fn check(&mut self, unit: usize, slot: usize, stage: u8) -> bool {
        let mask = bit(slot, stage);
        if self.nodes[unit].check_mask & mask != 0 {
            return true;
        }
        for dep in self.nodes[unit].deps[slot].clone() {
            if let Dep::Node(target) = dep {
                if target == unit {
                    continue;
                }
                if !self.nodes[target].appended {
                    return false;
                }
            }
            // Unresolved and watcher edges pass: watcher edges
            // resolve in Java (companion source added at host
            // parse2); unresolved edges are catalog-resolution
            // gaps in the simulation (Java fails them at
            // `CompilerAPI.java:1130` — deferred, see
            // `docs/workflow/driver-f74-residue.md`).
            if dep == Dep::Unresolved || dep == Dep::Watcher {
                continue;
            }
            if !self.workflow_ge(dep, stage) || !self.typeinfo_of(dep) {
                return false;
            }
        }
        self.nodes[unit].check_mask |= mask;
        true
    }

    fn check_inheritance(&mut self, unit: usize, stage: u8, seen: &mut HashSet<usize>) -> bool {
        if !seen.insert(unit) {
            return true;
        }
        if !self.check(unit, 0, stage) {
            return false;
        }
        for dep in self.nodes[unit].deps[0].clone() {
            if let Some(target) = dep.node()
                && target != unit
            {
                if !self.nodes[target].appended {
                    return false;
                }
                if !self.check_inheritance(target, stage, seen) {
                    return false;
                }
            }
        }
        true
    }

    fn check_deep(
        &mut self,
        unit: usize,
        slot: usize,
        stage: u8,
        seen: &mut HashSet<usize>,
    ) -> bool {
        let mask = bit(slot, stage);
        if self.nodes[unit].deep_mask & mask != 0 {
            return true;
        }
        seen.insert(unit);
        if !self.check(unit, slot, A3) {
            return false;
        }
        for dep in self.nodes[unit].deps[slot].clone() {
            let Some(target) = dep.node() else { continue };
            if target == unit || seen.contains(&target) {
                continue;
            }
            if !self.nodes[target].appended {
                return false;
            }
            for child in [0_usize, 2, 3] {
                if !self.check_deep(target, child, stage, seen) {
                    return false;
                }
            }
        }
        self.nodes[unit].deep_mask |= mask;
        true
    }

    fn ready(&mut self, unit: usize) -> bool {
        let st = self.nodes[unit].stage;
        if st < 2 {
            return true;
        }
        if st == 2 {
            // MXML `parse2` is ungated for document hosts (validated
            // offline against the Java stage-order dump).
            if has_ext(&self.nodes[unit].name, "mxml") {
                return true;
            }
            return self.check(unit, 0, P2);
        }
        if st == 3 {
            return true;
        }
        if st == 4 {
            return self.check_inheritance(unit, A2, &mut HashSet::new())
                && self.check(unit, 1, A2);
        }
        if st == 5 {
            return self.check_inheritance(unit, A3, &mut HashSet::new())
                && self.check(unit, 2, A2)
                && self.check(unit, 1, A3)
                && self.check(unit, 3, A2);
        }
        if st == 6 {
            return self.check_inheritance(unit, A4, &mut HashSet::new())
                && self.check(unit, 1, A4)
                && self.check_deep(unit, 2, A3, &mut HashSet::new())
                && self.check_deep(unit, 3, A3, &mut HashSet::new());
        }
        true
    }

    /// `calculateBudget` (`CompilerAPI.java:1050-1062`): MXML costs
    /// `size * 4.5 / factor`, AS costs `size / factor`, where
    /// `factor` is `CompilerConfiguration.factor()` threaded from
    /// the driver (default 1000).
    fn calculate_budget(&self, node: usize) -> f64 {
        let nd = &self.nodes[node];
        if nd.kind != NodeKind::As {
            return 0.0;
        }
        if has_ext(&nd.name, "mxml") {
            f64::from(nd.size) * 4.5 / self.factor
        } else {
            f64::from(nd.size) / self.factor
        }
    }

    /// `nextSource`: tiered ready-source picker with the 100-unit
    /// budget cap on the application tiers.
    pub(super) fn next_source(&mut self) -> Option<Vec<Option<usize>>> {
        let mut targets: Vec<Option<usize>> = vec![None; self.sources.len()];
        let mut count = 0_usize;
        let mut is_done = 0_usize;
        for index in (0..self.sources.len()).rev() {
            let node = self.sources[index];
            if self.nodes[node].stage >= GEN {
                is_done += 1;
                continue;
            }
            if !self.ready(node) {
                continue;
            }
            targets[index] = Some(node);
            count += 1;
        }
        if count == 0 {
            if is_done == self.sources.len() {
                return Some(self.sources.iter().map(|&n| Some(n)).collect());
            }
            return None;
        }
        let mut bits = vec![false; self.sources.len()];
        let mut budget = 0.0_f64;
        for tier in 1..=11_u8 {
            for index in (0..self.sources.len()).rev() {
                if budget >= 100.0 {
                    break;
                }
                let Some(node) = targets[index] else { continue };
                let nd = &self.nodes[node];
                let library = matches!(nd.kind, NodeKind::Swc | NodeKind::Player);
                let hit = match tier {
                    1 => (6..GEN).contains(&nd.stage),
                    2 => (4..6).contains(&nd.stage),
                    3 => nd.stage == 6,
                    4 => nd.stage == 3,
                    5 => nd.stage == 0,
                    6 => nd.stage == 4 && library,
                    7 => nd.stage == 2 && library,
                    8 => nd.stage == 1 && library,
                    9 => nd.stage == 4 && !library,
                    10 => nd.stage == 2 && !library,
                    _ => nd.stage == 1 && !library,
                };
                if hit {
                    if tier >= 9 {
                        budget += self.calculate_budget(node);
                    }
                    bits[index] = true;
                }
            }
        }
        Some(
            self.sources
                .iter()
                .enumerate()
                .map(|(index, &node)| bits[index].then_some(node))
                .collect(),
        )
    }
}
