// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.math.area.ChainEnd`
//! (Java partner cycles port as `Weak`
//! back-references so resolved chains do not
//! leak; `InternalError` throws port as
//! panics).

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::area_op::{ETAG_ENTER, ETAG_IGNORE};
use super::curve_link::{CurveLink, CurveLinkRef};

/// Shared chain end (Java `ChainEnd`).
pub type ChainEndRef = Rc<RefCell<ChainEnd>>;

/// Chain end (Java `ChainEnd`).
#[derive(Debug)]
pub struct ChainEnd {
    /// Chain head (Java `head`).
    pub head: CurveLinkRef,
    /// Chain tail (Java `tail`).
    pub tail: CurveLinkRef,
    partner: Option<Weak<RefCell<ChainEnd>>>,
    etag: i32,
}

impl ChainEnd {
    /// New chain end (Java constructor).
    #[must_use]
    pub fn new(first: &CurveLinkRef, partner: Option<&ChainEndRef>) -> ChainEndRef {
        let etag = first.borrow().etag;
        Rc::new(RefCell::new(Self {
            head: Rc::clone(first),
            tail: Rc::clone(first),
            partner: partner.map(Rc::downgrade),
            etag,
        }))
    }

    /// Chain head (Java `getChain`).
    #[must_use]
    pub fn get_chain(this: &ChainEndRef) -> CurveLinkRef {
        Rc::clone(&this.borrow().head)
    }

    /// Sets partner (Java `setOtherEnd`).
    pub fn set_other_end(this: &ChainEndRef, partner: &ChainEndRef) {
        this.borrow_mut().partner = Some(Rc::downgrade(partner));
    }

    /// Partner (Java `getPartner`).
    #[must_use]
    pub fn get_partner(this: &ChainEndRef) -> Option<ChainEndRef> {
        this.borrow().partner.as_ref().and_then(Weak::upgrade)
    }

    /// Edge tag (Java `etag` field read in
    /// `AreaOp`).
    #[must_use]
    pub fn get_etag(this: &ChainEndRef) -> i32 {
        this.borrow().etag
    }

    /// Links two chains (Java `linkTo`); returns
    /// the completed chain head when a contour
    /// closes on itself.
    #[expect(
        clippy::expect_used,
        reason = "resolveLinks pairs partners before linkTo"
    )]
    pub fn link_to(this: &ChainEndRef, that: &ChainEndRef) -> Option<CurveLinkRef> {
        let (etag_this, etag_that) = (Self::get_etag(this), Self::get_etag(that));
        assert!(
            etag_this != ETAG_IGNORE && etag_that != ETAG_IGNORE,
            "ChainEnd linked more than once!"
        );
        assert!(etag_this != etag_that, "Linking chains of the same type!");
        let (enter, exit) = if etag_this == ETAG_ENTER {
            (Rc::clone(this), Rc::clone(that))
        } else {
            (Rc::clone(that), Rc::clone(this))
        };
        this.borrow_mut().etag = ETAG_IGNORE;
        that.borrow_mut().etag = ETAG_IGNORE;
        {
            let exit_head = {
                let exit_ref = exit.borrow();
                Rc::clone(&exit_ref.head)
            };
            let exit_tail = {
                let exit_ref = exit.borrow();
                Rc::clone(&exit_ref.tail)
            };
            let enter_tail = {
                let enter_ref = enter.borrow();
                Rc::clone(&enter_ref.tail)
            };
            CurveLink::set_next(&enter_tail, Some(exit_head));
            enter.borrow_mut().tail = exit_tail;
        }
        let partner_of_enter = Self::get_partner(&enter);
        if partner_of_enter
            .as_ref()
            .is_some_and(|partner| Rc::ptr_eq(partner, &exit))
        {
            return Some(Self::get_chain(&enter));
        }
        let otherenter = Self::get_partner(&exit).expect("exit partner set by resolveLinks");
        let otherexit = partner_of_enter.expect("enter partner set by resolveLinks");
        Self::set_other_end(&otherenter, &otherexit);
        Self::set_other_end(&otherexit, &otherenter);
        let enter_head = Self::get_chain(&enter);
        let enter_head_top = enter_head.borrow().ytop;
        let other_head = Self::get_chain(&otherenter);
        let other_head_top = other_head.borrow().ytop;
        if enter_head_top < other_head_top {
            let enter_tail = {
                let enter_ref = enter.borrow();
                Rc::clone(&enter_ref.tail)
            };
            CurveLink::set_next(&enter_tail, Some(other_head));
            otherenter.borrow_mut().head = enter_head;
        } else {
            let otherexit_tail = {
                let ref_o = otherexit.borrow();
                Rc::clone(&ref_o.tail)
            };
            CurveLink::set_next(&otherexit_tail, Some(enter_head));
            let enter_tail = {
                let enter_ref = enter.borrow();
                Rc::clone(&enter_ref.tail)
            };
            otherexit.borrow_mut().tail = enter_tail;
        }
        None
    }

    /// Appends/prepends a link (Java `addLink`).
    pub fn add_link(this: &ChainEndRef, newlink: &CurveLinkRef) {
        if Self::get_etag(this) == ETAG_ENTER {
            let tail = {
                let me = this.borrow();
                Rc::clone(&me.tail)
            };
            if !CurveLink::absorb_link(&tail, newlink) {
                CurveLink::set_next(&tail, Some(Rc::clone(newlink)));
                this.borrow_mut().tail = Rc::clone(newlink);
            }
        } else {
            let head = {
                let me = this.borrow();
                Rc::clone(&me.head)
            };
            if !CurveLink::absorb_link(&head, newlink) {
                CurveLink::set_next(newlink, Some(head));
                this.borrow_mut().head = Rc::clone(newlink);
            }
        }
    }

    /// X at the open end (Java `getX`).
    #[must_use]
    pub fn get_x(this: &ChainEndRef) -> f64 {
        let (etag, link) = {
            let me = this.borrow();
            (
                me.etag,
                if me.etag == ETAG_ENTER {
                    Rc::clone(&me.tail)
                } else {
                    Rc::clone(&me.head)
                },
            )
        };
        let _ = etag;
        let l = link.borrow();
        l.curve.x_for_y(l.ybot)
    }
}
