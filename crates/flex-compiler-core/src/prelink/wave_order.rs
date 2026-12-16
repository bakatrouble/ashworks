//! `CompilerAPI.batch2` source-append order for the FlexInit harvest.
//!
//! Java's `units` list is parallel to `sources` (`CompilerAPI.java:413-425`),
//! and `sources` grows by append inside the `findDefinition` calls of the
//! resolve passes (`CompilerAPI.java:3261-3265`): `resolveInheritance`
//! after `parse1`, `resolveNamespace` after `analyze1`, `resolveType` +
//! `resolveExpression` after `analyze2`, `resolveExpression` again at
//! `generate`/`postprocess` (`CompilerAPI.java:446-588`). Each batch2 wave
//! advances every ready source one stage (`nextSource`,
//! `CompilerAPI.java:604-719`, readiness = [`check`]/`checkInheritance`
//! workflow+typeInfo gates at `:1103-1151`), so inheritance-discovered
//! sources land ahead of type-discovered ones — the order
//! `PreLink.processInitClass` unions styles in (`PreLink.java:989-1016`).
//!
//! [`wave_append_order`] is the pure wave core over an abstract unit
//! graph; `super::wave_graph::unit_groups` builds that graph from
//! the port's compilation units and SWC catalogs, then appends
//! PreLink-round skin sources (`PreLink.run` style walks re-batch,
//! `CompilerAPI.java:1591-1613`).

use std::collections::HashSet;

/// One dependency edge of a wave unit, pre-resolved by the adapter:
/// `target` is the unit index a `findDefinition` append would return
/// (`None` = unresolved MultiName, skipped by appends and `check`),
/// `done` marks pre-completed builtin (playerglobal) sources from
/// `getCommonBuiltinClasses` (`CompilerAPI.java:1518`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveDep {
    /// Appended unit index, when the name resolves to a wave unit.
    pub target: Option<usize>,
    /// Resolves to a pre-completed builtin source (workflow complete).
    pub done: bool,
}

/// A wave unit's dependency categories in Java set-iteration input
/// order (encounter order; `resolve*` appends in this sequence).
#[derive(Debug, Default, Clone)]
pub struct WaveUnit {
    /// `inheritance` set (`parse1` appends).
    pub inheritance: Vec<WaveDep>,
    /// `namespaces` set (`analyze1` appends).
    pub namespaces: Vec<WaveDep>,
    /// `types` set (`analyze2` appends first).
    pub types: Vec<WaveDep>,
    /// `expressions` set (`analyze2` appends second, then generate).
    pub expressions: Vec<WaveDep>,
    /// Completed-stage count at which `typeInfo` becomes present
    /// (ABC units: after `parse1`; MXML units: after `parse2`).
    pub typeinfo_after: u8,
}

/// Stage indices (`CompilerAPI.java:229-244` workflow bits).
const P1: u8 = 1;
const P2: u8 = 2;
const A1: u8 = 3;
const A2: u8 = 4;
const A3: u8 = 5;
const A4: u8 = 6;
const GEN: u8 = 7;
const POST: u8 = 8;

/// Resumable batch2 wave simulation (`batch2` + `nextSource`).
#[derive(Debug)]
pub struct WaveSim {
    units: Vec<WaveUnit>,
    stage: Vec<u8>,
    typeinfo: Vec<bool>,
    checkbits: Vec<HashSet<(u8, u8)>>,
    appended: Vec<bool>,
    order: Vec<usize>,
}

impl WaveSim {
    /// Fresh simulator over `units` (nothing appended yet).
    #[must_use]
    pub fn new(units: Vec<WaveUnit>) -> Self {
        let count = units.len();
        Self {
            units,
            stage: vec![0; count],
            typeinfo: vec![false; count],
            checkbits: vec![HashSet::new(); count],
            appended: vec![false; count],
            order: Vec::new(),
        }
    }

    /// Append a unit (`findDefinition` on a not-yet-present source).
    /// Returns `false` when it was already present.
    pub fn append(&mut self, unit: usize) -> bool {
        if unit >= self.units.len() || self.appended[unit] {
            return false;
        }
        self.appended[unit] = true;
        self.order.push(unit);
        true
    }

    /// Whether `unit` has been appended.
    #[must_use]
    pub fn is_appended(&self, unit: usize) -> bool {
        self.appended.get(unit).copied().unwrap_or(false)
    }

    /// Append order so far.
    #[must_use]
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    fn deps(&self, unit: usize, cat: u8) -> &[WaveDep] {
        let u = &self.units[unit];
        match cat {
            b'i' => &u.inheritance,
            b'n' => &u.namespaces,
            b's' => &u.types,
            _ => &u.expressions,
        }
    }

    fn workflow_ge(&self, dep: WaveDep, stage: u8) -> bool {
        match dep.target {
            None => dep.done,
            Some(t) => dep.done || self.stage[t] > stage,
        }
    }

    fn typeinfo_of(&self, dep: WaveDep) -> bool {
        match dep.target {
            None => dep.done,
            Some(t) => dep.done || self.typeinfo[t],
        }
    }

    /// `check(unit, typesId, types, workflow)`: every resolved dep at
    /// workflow ≥ `stage` with typeInfo present (cached in checkBits).
    fn check(&mut self, unit: usize, cat: u8, stage: u8) -> bool {
        if self.checkbits[unit].contains(&(cat, stage)) {
            return true;
        }
        for &dep in self.deps(unit, cat) {
            if dep.target == Some(unit) {
                continue;
            }
            if dep.target.is_none() && !dep.done {
                continue;
            }
            if !self.workflow_ge(dep, stage) || !self.typeinfo_of(dep) {
                return false;
            }
        }
        self.checkbits[unit].insert((cat, stage));
        true
    }

    /// `checkInheritance`: `check` over the whole inheritance chain.
    fn check_inheritance(&mut self, unit: usize, stage: u8, seen: &mut HashSet<usize>) -> bool {
        if !seen.insert(unit) {
            return true;
        }
        if !self.check(unit, b'i', stage) {
            return false;
        }
        let deps: Vec<WaveDep> = self.deps(unit, b'i').to_vec();
        for dep in deps {
            if let Some(t) = dep.target
                && t != unit
                && !self.check_inheritance(t, stage, seen)
            {
                return false;
            }
        }
        true
    }

    fn ready(&mut self, unit: usize, stage: u8) -> bool {
        match stage {
            P2 => self.check(unit, b'i', P2),
            A2 => {
                self.check_inheritance(unit, A2, &mut HashSet::new()) && self.check(unit, b'n', A2)
            }
            A3 => {
                self.check_inheritance(unit, A3, &mut HashSet::new())
                    && self.check(unit, b's', A2)
                    && self.check(unit, b'n', A3)
            }
            A4 => {
                self.check_inheritance(unit, A4, &mut HashSet::new())
                    && self.check(unit, b's', A3)
                    && self.check(unit, b'n', A4)
            }
            GEN => {
                self.check_inheritance(unit, GEN, &mut HashSet::new())
                    && self.check(unit, b's', GEN)
                    && self.check(unit, b'n', GEN)
            }
            _ => true,
        }
    }

    fn append_deps(&mut self, unit: usize, cat: u8) {
        let deps: Vec<WaveDep> = self.deps(unit, cat).to_vec();
        for dep in deps {
            if let Some(t) = dep.target
                && t != unit
            {
                self.append(t);
            }
        }
    }

    /// Run waves to fixpoint (no ready source advances). Resumable:
    /// call again after further [`append`](Self::append) calls.
    pub fn run(&mut self) {
        loop {
            let mut progress = false;
            for idx in 0..self.order.len() {
                let unit = self.order[idx];
                let stage = self.stage[unit];
                if stage >= POST || !self.ready(unit, stage) {
                    continue;
                }
                progress = true;
                match stage {
                    P1 => self.append_deps(unit, b'i'),
                    A1 => self.append_deps(unit, b'n'),
                    A2 => {
                        self.append_deps(unit, b's');
                        self.append_deps(unit, b'e');
                    }
                    GEN | POST => self.append_deps(unit, b'e'),
                    _ => {}
                }
                self.stage[unit] += 1;
                if self.stage[unit] > self.units[unit].typeinfo_after {
                    self.typeinfo[unit] = true;
                }
            }
            if !progress {
                break;
            }
        }
    }
}

/// One-shot wave order: seed `seeds` in order, run to fixpoint.
#[must_use]
pub fn wave_append_order(seeds: &[usize], units: Vec<WaveUnit>) -> Vec<usize> {
    let mut sim = WaveSim::new(units);
    for &s in seeds {
        sim.append(s);
    }
    sim.run();
    sim.order().to_vec()
}
