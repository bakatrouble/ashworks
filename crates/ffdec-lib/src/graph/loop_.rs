// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.Loop`.
//!
//! Java `Set<GraphPart>`/`Set<GraphPartEdge>` fields become ordered
//! `Vec`s with `contains_part`-style membership (Java set equality
//! is `(start, end)` / endpoint equality); insertion order is
//! preserved, which only stabilizes iteration order vs Java's
//! unspecified `HashSet` order. `parentLoop` is shared-cyclic in
//! Java, hence `Rc<RefCell<Loop>>` ([`LoopRef`]).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_part_edge::GraphPartEdge;

/// Shared loop reference (Java `Loop` object identity).
pub type LoopRef = Rc<RefCell<Loop>>;

/// A loop in a graph (Java `Loop`).
#[derive(Debug)]
pub struct Loop {
    /// Continue part (Java `loopContinue`).
    pub loop_continue: Option<GraphPartRef>,
    /// Break part (Java `loopBreak`).
    pub loop_break: Option<GraphPartRef>,
    /// Precontinue part: executed before the continue part, e.g.
    /// the increment of a `for` loop (Java `loopPreContinue`).
    pub loop_pre_continue: Option<GraphPartRef>,
    /// Back edges of the loop (Java `backEdges`).
    pub back_edges: Vec<GraphPartRef>,
    /// Break candidates (Java `breakCandidates`).
    pub break_candidates: Vec<GraphPartRef>,
    /// Levels of the break candidates (Java `breakCandidatesLevels`).
    pub break_candidates_levels: Vec<i32>,
    /// Unique id (Java `id`).
    pub id: i64,
    /// Mark for leads-to method (Java `leadsToMark`).
    pub leads_to_mark: i32,
    /// Mark for reachable method (Java `reachableMark`).
    pub reachable_mark: i32,
    /// Phase: whether the loop is already processed (Java `phase`).
    pub phase: i32,
    /// Break candidates are locked (Java `breakCandidatesLocked`).
    pub break_candidates_locked: i32,
    /// Stop parts before entering the loop (Java `stopParts`).
    pub stop_parts: Vec<GraphPartRef>,
    /// Loop body parts (Java `loopBody`).
    pub loop_body: Vec<GraphPartRef>,
    /// Edges outside (Java `edgesOutside`).
    pub edges_outside: Vec<GraphPartEdge>,
    /// Order part (Java `orderPart`).
    pub order_part: Option<GraphPartRef>,
    /// Parent loop (Java `parentLoop`).
    pub parent_loop: Option<LoopRef>,
}

impl Loop {
    /// Constructs a loop (Java `Loop(long, GraphPart, GraphPart)`),
    /// returned as a shared reference.
    #[must_use]
    pub fn new(
        id: i64,
        loop_continue: Option<GraphPartRef>,
        loop_break: Option<GraphPartRef>,
    ) -> LoopRef {
        Rc::new(RefCell::new(Self {
            loop_continue,
            loop_break,
            loop_pre_continue: None,
            back_edges: Vec::new(),
            break_candidates: Vec::new(),
            break_candidates_levels: Vec::new(),
            id,
            leads_to_mark: 0,
            reachable_mark: 0,
            phase: 0,
            break_candidates_locked: 0,
            stop_parts: Vec::new(),
            loop_body: Vec::new(),
            edges_outside: Vec::new(),
            order_part: None,
            parent_loop: None,
        }))
    }

    /// Java `hashCode()`: `53 * 3 + (id ^ (id >>> 32))`.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast truncates the folded id to its low 32 bits"
    )]
    pub fn hash_code(&self) -> i32 {
        let folded = (self.id ^ (self.id >> 32)) as i32;
        53 * 3 + folded
    }

    /// Java `equals`: by `id` only.
    #[must_use]
    pub fn loop_eq(&self, other: &Loop) -> bool {
        self.id == other.id
    }

    /// Whether `part` is in the loop body.
    pub fn in_loop_body(&self, part: &GraphPartRef) -> bool {
        contains_part(&self.loop_body, part)
    }

    /// Java `toString()` (parts rendered via `GraphPart.toString`).
    #[must_use]
    pub fn to_string_java(&self) -> String {
        use std::fmt::Write as _;
        let mut edges = String::new();
        for (i, p) in self.back_edges.iter().enumerate() {
            if i > 0 {
                edges.push(',');
            }
            edges.push_str(&p.borrow().to_string());
        }
        let mut candidates = String::new();
        for (i, c) in self.break_candidates.iter().enumerate() {
            if i > 0 {
                candidates.push(',');
            }
            let _ = write!(
                candidates,
                "{} - level {}",
                c.borrow(),
                self.break_candidates_levels.get(i).copied().unwrap_or(0)
            );
        }
        let pre = match &self.loop_pre_continue {
            Some(p) => format!(",precontinue:{}", p.borrow()),
            None => String::new(),
        };
        let cont = match &self.loop_continue {
            Some(p) => p.borrow().to_string(),
            None => "null".to_string(),
        };
        let brk = match &self.loop_break {
            Some(p) => p.borrow().to_string(),
            None => "null".to_string(),
        };
        format!(
            "loop(id:{id}{pre},continue:{cont}, break:{brk}, phase:{phase}, backedges: {edges}, breakCandidates: {candidates})",
            id = self.id,
            phase = self.phase,
        )
    }
}

impl fmt::Display for Loop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_java())
    }
}
