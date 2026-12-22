// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.CurveLink`
//! (Java linked-list node ports as
//! `Rc<RefCell<CurveLink>>`; `InternalError`
//! throws port as panics).
#![expect(
    clippy::float_cmp,
    reason = "shared-endpoint tests compare copied curve coordinates for exact identity; near-equal coordinates are distinct endpoints by construction"
)]

use std::cell::RefCell;
use std::rc::Rc;

use super::curve::Curve;
use super::order0::Order0Curve;

/// Shared curve-link node (Java `CurveLink`).
pub type CurveLinkRef = Rc<RefCell<CurveLink>>;

/// Curve link (Java `CurveLink`).
#[derive(Debug)]
pub struct CurveLink {
    /// Wrapped curve (Java `curve`).
    pub curve: Rc<Curve>,
    /// Top Y (Java `ytop`).
    pub ytop: f64,
    /// Bottom Y (Java `ybot`).
    pub ybot: f64,
    /// Edge tag (Java `etag`).
    pub etag: i32,
    /// Next link (Java `next`).
    pub next: Option<CurveLinkRef>,
}

impl CurveLink {
    /// New link (Java constructor; range check
    /// panics like the Java `InternalError`).
    #[must_use]
    pub fn new(curve: Rc<Curve>, ystart: f64, yend: f64, etag: i32) -> CurveLinkRef {
        assert!(
            ystart >= curve.get_y_top() && yend <= curve.get_y_bot(),
            "bad curvelink [{ystart}=>{yend}] for {}",
            curve.to_debug_string()
        );
        Rc::new(RefCell::new(Self {
            curve,
            ytop: ystart,
            ybot: yend,
            etag,
            next: None,
        }))
    }

    /// Absorbs another link (Java `absorb`).
    pub fn absorb_link(this: &CurveLinkRef, link: &CurveLinkRef) -> bool {
        let (curve, ytop, ybot, etag) = {
            let l = link.borrow();
            (Rc::clone(&l.curve), l.ytop, l.ybot, l.etag)
        };
        Self::absorb(this, &curve, ytop, ybot, etag)
    }

    /// Absorbs a range (Java `absorb`).
    pub fn absorb(
        this: &CurveLinkRef,
        curve: &Rc<Curve>,
        ystart: f64,
        yend: f64,
        etag: i32,
    ) -> bool {
        {
            let me = this.borrow();
            if !Rc::ptr_eq(&me.curve, curve)
                || me.etag != etag
                || me.ybot < ystart
                || me.ytop > yend
            {
                return false;
            }
        }
        assert!(
            ystart >= curve.get_y_top() && yend <= curve.get_y_bot(),
            "bad curvelink [{ystart}=>{yend}] for {}",
            curve.to_debug_string()
        );
        let mut me = this.borrow_mut();
        me.ytop = me.ytop.min(ystart);
        me.ybot = me.ybot.max(yend);
        true
    }

    /// Empty range (Java `isEmpty`).
    #[must_use]
    pub fn is_empty_link(this: &CurveLinkRef) -> bool {
        let me = this.borrow();
        me.ytop == me.ybot
    }

    /// Sub-curve for this link (Java
    /// `getSubCurve`).
    #[must_use]
    pub fn sub_curve_of(this: &CurveLinkRef) -> Rc<Curve> {
        let (curve, ytop, ybot, etag) = {
            let me = this.borrow();
            (Rc::clone(&me.curve), me.ytop, me.ybot, me.etag)
        };
        if ytop == curve.get_y_top() && ybot == curve.get_y_bot() {
            Curve::with_direction(&curve, etag)
        } else {
            Curve::sub_curve(&curve, ytop, ybot, etag)
        }
    }

    /// Moveto curve at the link top (Java
    /// `getMoveto`).
    #[must_use]
    pub fn moveto_of(this: &CurveLinkRef) -> Rc<Curve> {
        let (x, y) = Self::x_top_of(this);
        Rc::new(Curve::Order0(Order0Curve::new(x, y)))
    }

    /// X at top (Java `getXTop`).
    #[must_use]
    pub fn x_top_of(this: &CurveLinkRef) -> (f64, f64) {
        let me = this.borrow();
        (me.curve.x_for_y(me.ytop), me.ytop)
    }

    /// Sets next (Java `setNext`).
    pub fn set_next(this: &CurveLinkRef, next: Option<CurveLinkRef>) {
        this.borrow_mut().next = next;
    }

    /// Next link (Java `getNext`).
    #[must_use]
    pub fn next_of(this: &CurveLinkRef) -> Option<CurveLinkRef> {
        this.borrow().next.clone()
    }
}
