// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.GraphPart` (data + identity
//! helpers in `mod`, `leadsTo`/`hasPathTo`/`getReachableParts` in
//! `reachability`, `VisitedGraphParts` in `visited`).
//!
//! Java `GraphPart` is a mutable object shared by reference all over
//! `Graph`/`LoopDetector`, with equality by `(start, end)` and a
//! hash code over `start` only. Rust idiom: [`GraphPartRef`] =
//! `Rc<RefCell<GraphPart>>` preserves the aliasing; equality is the
//! free function [`part_eq`], the Java hash is [`part_hash`], and
//! set/map keying uses [`part_key`] `(start, end)`.

use std::cell::RefCell;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::graph::graph_path::GraphPath;

pub mod reachability;
pub mod visited;

/// Shared, mutable graph part (Java `GraphPart` reference).
pub type GraphPartRef = Rc<RefCell<GraphPart>>;

/// Whether `list` contains a part `(start, end)`-equal to `part`
/// (Java `List.contains`/`Set.contains` over `GraphPart` equality).
pub fn contains_part(list: &[GraphPartRef], part: &GraphPartRef) -> bool {
    list.iter().any(|p| part_eq(p, part))
}

/// Java `GraphPart` equality: `(start, end)` (Java `equals`).
pub fn part_eq(a: &GraphPartRef, b: &GraphPartRef) -> bool {
    if Rc::ptr_eq(a, b) {
        return true;
    }
    let a = a.borrow();
    let b = b.borrow();
    a.start == b.start && a.end == b.end
}

/// Java `GraphPart` hash code (`83 * 3 + start`).
pub fn part_hash(part: &GraphPartRef) -> i32 {
    part.borrow().hash_code()
}

/// `(start, end)` set/map key for a part.
pub fn part_key(part: &GraphPartRef) -> (i32, i32) {
    let p = part.borrow();
    (p.start, p.end)
}

/// Represents a part of a graph: a block of instructions executed in
/// sequence; no jumps or branches inside a part (Java `GraphPart`).
pub struct GraphPart {
    /// Start IP (Java `start`).
    pub start: i32,
    /// End IP (Java `end`).
    pub end: i32,
    /// Next parts (Java `nextParts`).
    pub next_parts: Vec<GraphPartRef>,
    /// Path (Java `path`).
    pub path: GraphPath,
    /// Previous parts (Java `refs`).
    pub refs: Vec<GraphPartRef>,
    /// Level in the graph (Java `level`).
    pub level: i32,
    /// Closed time: the node is closed when all its input edges are
    /// already visited (Java `closedTime`).
    pub closed_time: i32,
}

impl GraphPart {
    /// Constructs a new `GraphPart` (Java `GraphPart(int, int)`),
    /// returned as a shared reference.
    #[must_use]
    pub fn new(start: i32, end: i32) -> GraphPartRef {
        Rc::new(RefCell::new(Self {
            start,
            end,
            next_parts: Vec::new(),
            path: GraphPath::new(),
            refs: Vec::new(),
            level: 0,
            closed_time: 0,
        }))
    }

    /// Java `hashCode()`: `3`, then `83 * hash + start`.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        83 * 3 + self.start
    }

    /// Checks if this part contains an IP (Java `containsIP`).
    #[must_use]
    pub fn contains_ip(&self, ip: i32) -> bool {
        ip >= self.start && ip <= self.end
    }

    /// Gets the height of this part (Java `getHeight()`):
    /// number of instructions in this part.
    #[must_use]
    pub fn get_height(&self) -> i32 {
        self.end - self.start + 1
    }

    /// Gets the IP at offset from start (Java `getPosAt`).
    #[must_use]
    pub fn get_pos_at(&self, offset: i32) -> i32 {
        self.start + offset
    }

    /// Gets the sub parts; currently only self is allowed
    /// (Java `getSubParts()`).
    pub fn sub_parts(this: &GraphPartRef) -> Vec<GraphPartRef> {
        vec![this.clone()]
    }

    /// Java `toString()`.
    #[must_use]
    pub fn to_string_java(&self) -> String {
        if self.end < self.start {
            return format!("<-> {}-{}", self.start + 1, self.end + 1);
        }
        let print_start = self.start.wrapping_add(1);
        let print_end = self.end.wrapping_add(1);
        let wrap = |n: i32| {
            if n < 0 {
                format!("({n})")
            } else {
                n.to_string()
            }
        };
        format!("{}-{}", wrap(print_start), wrap(print_end))
    }
}

/// Shallow `Debug` (FLEX-317): `next_parts`/`refs` are CFG edges and
/// the part graph is cyclic (loop back edges point back to earlier
/// parts), so the derived `Debug` recursed through the cycle forever
/// and aborted the process with a native stack overflow whenever any
/// `{:?}` formatting reached a part (22 corpus files in the FLEX-255
/// fresh Games sweep). Edge lists print as counts only; nothing in
/// the port consumes the derived format. Java `GraphPart` has no
/// recursive `toString` either (its `toString` is the `start-end`
/// range, see [`GraphPart::to_string_java`]).
impl fmt::Debug for GraphPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GraphPart")
            .field("start", &self.start)
            .field("end", &self.end)
            .field("next_parts", &self.next_parts.len())
            .field("path", &self.path)
            .field("refs", &self.refs.len())
            .field("level", &self.level)
            .field("closed_time", &self.closed_time)
            .finish()
    }
}

impl fmt::Display for GraphPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_java())
    }
}

/// Equality by `(start, end)` (Java `equals`); note the Java hash
/// code uses `start` only, which stays consistent (equal parts
/// share `start`).
impl PartialEq for GraphPart {
    fn eq(&self, other: &Self) -> bool {
        self.start == other.start && self.end == other.end
    }
}

impl Eq for GraphPart {}

impl Hash for GraphPart {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash_code().hash(state);
    }
}
