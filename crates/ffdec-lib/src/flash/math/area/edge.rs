// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.Edge`
//! (Java mutable fields port as `Cell`s since
//! edges are shared `Rc`s, mirroring Java
//! references; the `compareTo` cache likewise).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::area_op::{CTAG_LEFT, ETAG_ENTER, ETAG_EXIT, ETAG_IGNORE};
use super::curve::Curve;

/// Active edge (Java `Edge`).
#[derive(Debug)]
pub struct Edge {
    /// Wrapped curve (Java `curve`).
    pub curve: Rc<Curve>,
    ctag: i32,
    etag: Cell<i32>,
    activey: Cell<f64>,
    equivalence: Cell<i32>,
    cached_other: RefCell<Option<Rc<Edge>>>,
    cache_result: Cell<i32>,
    cache_limit: Cell<f64>,
}

impl Edge {
    /// Constants (Java `INIT_PARTS`/`GROW_PARTS`;
    /// retained for parity, unused by the port).
    pub const INIT_PARTS: i32 = 4;
    /// Grow step (Java `GROW_PARTS`).
    pub const GROW_PARTS: i32 = 10;

    /// New edge (Java `Edge(curve, ctag)`).
    #[must_use]
    pub fn new(curve: Rc<Curve>, ctag: i32) -> Rc<Self> {
        Self::with_etag(curve, ctag, ETAG_IGNORE)
    }

    /// New edge with etag (Java
    /// `Edge(curve, ctag, etag)`).
    #[must_use]
    pub fn with_etag(curve: Rc<Curve>, ctag: i32, etag: i32) -> Rc<Self> {
        Rc::new(Self {
            curve,
            ctag,
            etag: Cell::new(etag),
            activey: Cell::new(0.0),
            equivalence: Cell::new(0),
            cached_other: RefCell::new(None),
            cache_result: Cell::new(0),
            cache_limit: Cell::new(0.0),
        })
    }

    /// Wrapped curve (Java `getCurve`).
    #[must_use]
    pub fn get_curve(&self) -> &Rc<Curve> {
        &self.curve
    }

    /// Curve tag (Java `getCurveTag`).
    #[must_use]
    pub const fn get_curve_tag(&self) -> i32 {
        self.ctag
    }

    /// Edge tag (Java `getEdgeTag`).
    #[must_use]
    pub fn get_edge_tag(&self) -> i32 {
        self.etag.get()
    }

    /// Sets edge tag (Java `setEdgeTag`).
    pub fn set_edge_tag(&self, etag: i32) {
        self.etag.set(etag);
    }

    /// Equivalence class (Java `getEquivalence`).
    #[must_use]
    pub fn get_equivalence(&self) -> i32 {
        self.equivalence.get()
    }

    /// Sets equivalence (Java `setEquivalence`).
    pub fn set_equivalence(&self, eq: i32) {
        self.equivalence.set(eq);
    }

    /// Ordering with compare cache (Java
    /// `Edge.compareTo`).
    #[expect(clippy::collapsible_if, reason = "Java cache-check nesting preserved")]
    pub fn compare_to(self: &Rc<Self>, other: &Rc<Self>, yrange: &mut [f64; 2]) -> i32 {
        {
            let last = self.cached_other.borrow();
            if let Some(cached_other) = last.as_ref() {
                if Rc::ptr_eq(cached_other, other) && yrange[0] < self.cache_limit.get() {
                    if yrange[1] > self.cache_limit.get() {
                        yrange[1] = self.cache_limit.get();
                    }
                    return self.cache_result.get();
                }
            }
        }
        {
            let other_last = other.cached_other.borrow();
            if let Some(other_cached_other) = other_last.as_ref() {
                if Rc::ptr_eq(other_cached_other, self) && yrange[0] < other.cache_limit.get() {
                    if yrange[1] > other.cache_limit.get() {
                        yrange[1] = other.cache_limit.get();
                    }
                    return -other.cache_result.get();
                }
            }
        }
        let ret = self.curve.compare_to(&other.curve, yrange);
        *self.cached_other.borrow_mut() = Some(Rc::clone(other));
        self.cache_limit.set(yrange[1]);
        self.cache_result.set(ret);
        ret
    }

    /// Records classification (Java `record`).
    pub fn record(&self, yend: f64, etag: i32) {
        self.activey.set(yend);
        self.etag.set(etag);
    }

    /// Active for `y` with `etag` (Java
    /// `isActiveFor`).
    #[must_use]
    pub fn is_active_for(&self, y: f64, etag: i32) -> bool {
        self.etag.get() == etag && self.activey.get() >= y
    }

    /// Debug rendering (Java `toString`).
    #[must_use]
    pub fn to_debug_string(&self) -> String {
        let side = if self.ctag == CTAG_LEFT { "L" } else { "R" };
        let tag = match self.etag.get() {
            x if x == ETAG_ENTER => "I",
            x if x == ETAG_EXIT => "O",
            _ => "N",
        };
        format!("Edge[{}, {}, {}]", self.curve.to_debug_string(), side, tag)
    }
}

impl std::fmt::Display for Edge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_debug_string())
    }
}
