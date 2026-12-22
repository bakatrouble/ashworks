// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.AreaOp`
//! (operator classification + `calculate`;
//! `pruneEdges`/`resolveLinks` split into
//! `area_op_prune`).

use std::rc::Rc;

use super::curve::Curve;
use super::curve_link::{CurveLink, CurveLinkRef};
use super::edge::Edge;

/// Left curve tag (Java `CTAG_LEFT`).
pub const CTAG_LEFT: i32 = 0;
/// Right curve tag (Java `CTAG_RIGHT`).
pub const CTAG_RIGHT: i32 = 1;
/// Ignore classification (Java `ETAG_IGNORE`).
pub const ETAG_IGNORE: i32 = 0;
/// Enter classification (Java `ETAG_ENTER`).
pub const ETAG_ENTER: i32 = 1;
/// Exit classification (Java `ETAG_EXIT`).
pub const ETAG_EXIT: i32 = -1;
/// Inside state (Java `RSTAG_INSIDE`).
pub const RSTAG_INSIDE: i32 = 1;
/// Outside state (Java `RSTAG_OUTSIDE`).
pub const RSTAG_OUTSIDE: i32 = -1;

/// Boolean/winding operator kind (Java `AreaOp`
/// subclasses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaOpKind {
    /// Union (Java `AddOp`).
    Add,
    /// Difference (Java `SubOp`).
    Sub,
    /// Intersection (Java `IntOp`).
    Int,
    /// Exclusive or (Java `XorOp`).
    Xor,
    /// Non-zero winding (Java `NZWindOp`).
    NzWind,
    /// Even-odd winding (Java `EOWindOp`).
    EoWind,
}

/// Area operator (Java `AreaOp`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each accessed separately; packing into bits would only add accessors"
)]
#[derive(Debug, Clone, Copy)]
pub struct AreaOp {
    kind: AreaOpKind,
    in_left: bool,
    in_right: bool,
    in_result: bool,
    count: i32,
    inside: bool,
}

impl AreaOp {
    /// New operator (Java subclass instance).
    #[must_use]
    pub const fn new(kind: AreaOpKind) -> Self {
        Self {
            kind,
            in_left: false,
            in_right: false,
            in_result: false,
            count: 0,
            inside: false,
        }
    }

    /// Operator kind.
    #[must_use]
    pub const fn kind(&self) -> AreaOpKind {
        self.kind
    }

    /// Resets per-row state (Java `newRow`).
    pub fn new_row(&mut self) {
        self.in_left = false;
        self.in_right = false;
        self.in_result = false;
        self.count = 0;
        self.inside = false;
    }

    fn new_classification(&self, in_left: bool, in_right: bool) -> bool {
        match self.kind {
            AreaOpKind::Add => in_left || in_right,
            AreaOpKind::Sub => in_left && !in_right,
            AreaOpKind::Int => in_left && in_right,
            AreaOpKind::Xor => in_left != in_right,
            AreaOpKind::NzWind | AreaOpKind::EoWind => false,
        }
    }

    /// Classifies an edge (Java `classify`).
    pub fn classify(&mut self, e: &Rc<Edge>) -> i32 {
        match self.kind {
            AreaOpKind::NzWind => {
                let type0 = if self.count == 0 {
                    ETAG_ENTER
                } else {
                    ETAG_IGNORE
                };
                self.count += e.curve.get_direction();
                if self.count == 0 { ETAG_EXIT } else { type0 }
            }
            AreaOpKind::EoWind => {
                self.inside = !self.inside;
                if self.inside { ETAG_ENTER } else { ETAG_EXIT }
            }
            _ => {
                if e.get_curve_tag() == CTAG_LEFT {
                    self.in_left = !self.in_left;
                } else {
                    self.in_right = !self.in_right;
                }
                let new_class = self.new_classification(self.in_left, self.in_right);
                if self.in_result == new_class {
                    return ETAG_IGNORE;
                }
                self.in_result = new_class;
                if new_class { ETAG_ENTER } else { ETAG_EXIT }
            }
        }
    }

    /// Current result state (Java `getState`).
    #[must_use]
    pub const fn get_state(&self) -> i32 {
        let inside = match self.kind {
            AreaOpKind::NzWind => self.count != 0,
            AreaOpKind::EoWind => self.inside,
            _ => self.in_result,
        };
        if inside { RSTAG_INSIDE } else { RSTAG_OUTSIDE }
    }

    /// Runs the operator over two curve lists
    /// (Java `calculate`).
    #[must_use]
    pub fn calculate(&mut self, left: &[Rc<Curve>], right: &[Rc<Curve>]) -> Vec<Rc<Curve>> {
        let mut edges: Vec<Rc<Edge>> = Vec::new();
        Self::add_edges(&mut edges, left, CTAG_LEFT);
        Self::add_edges(&mut edges, right, CTAG_RIGHT);
        super::area_op_prune::prune_edges(edges, self)
    }

    fn add_edges(edges: &mut Vec<Rc<Edge>>, curves: &[Rc<Curve>], curvetag: i32) {
        for c in curves {
            if c.get_order() > 0 {
                edges.push(Edge::new(Rc::clone(c), curvetag));
            }
        }
    }
}

/// Emits completed contours (Java
/// `consumeSubCurves`).
pub(super) fn consume_sub_curves(subcurves: &mut Vec<CurveLinkRef>, curve: &mut Vec<Rc<Curve>>) {
    let drained: Vec<CurveLinkRef> = std::mem::take(subcurves);
    for link in drained {
        curve.push(CurveLink::moveto_of(&link));
        let mut current = Rc::clone(&link);
        let mut nextlink = Rc::clone(&link);
        while let Some(next) = CurveLink::next_of(&nextlink) {
            if !CurveLink::absorb_link(&current, &next) {
                curve.push(CurveLink::sub_curve_of(&current));
                current = Rc::clone(&next);
            }
            nextlink = next;
        }
        curve.push(CurveLink::sub_curve_of(&current));
    }
}
