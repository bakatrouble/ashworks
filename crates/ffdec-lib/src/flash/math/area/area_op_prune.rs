// SPDX-License-Identifier: LGPL-3.0-or-later
//! `pruneEdges`/`resolveLinks` split from
//! `area_op.rs` (Java `AreaOp` scanline
//! pruning; `InternalError` throws port as
//! panics, debug prints dropped).

#![expect(
    clippy::float_cmp,
    reason = "prune tests compare copied endpoint coordinates for exact identity before dropping degenerate segments"
)]

use std::rc::Rc;

use super::area_op::{
    AreaOp, ETAG_ENTER, ETAG_EXIT, ETAG_IGNORE, RSTAG_INSIDE, RSTAG_OUTSIDE, consume_sub_curves,
};
use super::chain_end::ChainEnd;
use super::curve::Curve;
use super::curve_link::{CurveLink, CurveLinkRef};
use super::edge::Edge;

type ChainEndRef = super::chain_end::ChainEndRef;

fn yx_top_cmp(a: &Rc<Edge>, b: &Rc<Edge>) -> std::cmp::Ordering {
    let (c1, c2) = (&a.curve, &b.curve);
    let (y1, y2) = (c1.get_y_top(), c2.get_y_top());
    if y1 == y2 {
        let (x1, x2) = (c1.get_x_top(), c2.get_x_top());
        if x1 == x2 {
            return std::cmp::Ordering::Equal;
        }
        return x1.total_cmp(&x2);
    }
    y1.total_cmp(&y2)
}

/// Scanline pruning (Java `pruneEdges`).
pub(super) fn prune_edges(mut edges: Vec<Rc<Edge>>, op: &mut AreaOp) -> Vec<Rc<Curve>> {
    let numedges = i64::try_from(edges.len()).unwrap_or(i64::MAX);
    if numedges < 2 {
        return Vec::new();
    }
    edges.sort_by(yx_top_cmp);
    let idx = |i: i64| usize::try_from(i).unwrap_or(0);
    let (mut left, mut right) = (0_i64, 0_i64);
    let mut yrange = [0.0_f64, 0.0_f64];
    let mut subcurves: Vec<CurveLinkRef> = Vec::new();
    let mut chains: Vec<ChainEndRef> = Vec::new();
    let mut links: Vec<CurveLinkRef> = Vec::new();
    let mut ret: Vec<Rc<Curve>> = Vec::new();
    while left < numedges {
        let mut y = yrange[0];
        let mut next = right - 1;
        let mut cur = right - 1;
        while cur >= left {
            let e = Rc::clone(&edges[idx(cur)]);
            if e.curve.get_y_bot() > y {
                if next > cur {
                    edges[idx(next)] = Rc::clone(&e);
                }
                next -= 1;
            }
            cur -= 1;
        }
        left = next + 1;
        if left >= right {
            if right >= numedges {
                break;
            }
            y = edges[idx(right)].curve.get_y_top();
            if y > yrange[0] {
                finalize_sub_curves(&mut subcurves, &mut chains);
            }
            yrange[0] = y;
        }
        while right < numedges {
            let e = &edges[idx(right)];
            if e.curve.get_y_top() > y {
                break;
            }
            right += 1;
        }
        yrange[1] = edges[idx(left)].curve.get_y_bot();
        if right < numedges {
            let ynext = edges[idx(right)].curve.get_y_top();
            if yrange[1] > ynext {
                yrange[1] = ynext;
            }
        }
        prune_sort_equivalences(&mut edges, left, right, &mut yrange);
        op.new_row();
        let ystart = yrange[0];
        let yend = yrange[1];
        prune_classify_row(&edges, op, left, right, ystart, yend, &mut links);
        let _ = op.get_state() == RSTAG_OUTSIDE;
        resolve_links(&mut subcurves, &mut chains, &links);
        links.clear();
        if !subcurves.is_empty() {
            consume_sub_curves(&mut subcurves, &mut ret);
        }
        yrange[0] = yend;
    }
    finalize_sub_curves(&mut subcurves, &mut chains);
    consume_sub_curves(&mut subcurves, &mut ret);
    ret
}

/// Equivalence insertion sort of one sweep row in
/// [`prune_edges`].
fn prune_sort_equivalences(edges: &mut [Rc<Edge>], left: i64, right: i64, yrange: &mut [f64; 2]) {
    let idx = |i: i64| usize::try_from(i).unwrap_or(0);
    let mut nexteq: i32 = 1;
    let mut cur = left;
    while cur < right {
        let e = Rc::clone(&edges[idx(cur)]);
        e.set_equivalence(0);
        let mut next = cur;
        while next > left {
            let prevedge = Rc::clone(&edges[idx(next - 1)]);
            let ordering = e.compare_to(&prevedge, yrange);
            assert!(
                yrange[1] > yrange[0],
                "backstepping to {} from {}",
                yrange[1],
                yrange[0]
            );
            if ordering >= 0 {
                if ordering == 0 {
                    let mut eq = prevedge.get_equivalence();
                    if eq == 0 {
                        eq = nexteq;
                        nexteq += 1;
                        prevedge.set_equivalence(eq);
                    }
                    e.set_equivalence(eq);
                }
                break;
            }
            edges[idx(next)] = prevedge;
            next -= 1;
        }
        edges[idx(next)] = e;
        cur += 1;
    }
}

/// Classify/record sweep of one row in
/// [`prune_edges`].
fn prune_classify_row(
    edges: &[Rc<Edge>],
    op: &mut AreaOp,
    left: i64,
    right: i64,
    ystart: f64,
    yend: f64,
    links: &mut Vec<CurveLinkRef>,
) {
    let idx = |i: i64| usize::try_from(i).unwrap_or(0);
    let mut cur = left;
    while cur < right {
        let mut e = Rc::clone(&edges[idx(cur)]);
        let eq = e.get_equivalence();
        let mut etag: i32;
        if eq != 0 {
            let origstate = op.get_state();
            etag = if origstate == RSTAG_INSIDE {
                ETAG_EXIT
            } else {
                ETAG_ENTER
            };
            let mut activematch: Option<Rc<Edge>> = None;
            let mut longestmatch = Rc::clone(&e);
            let mut furthesty = yend;
            loop {
                op.classify(&e);
                if activematch.is_none() && e.is_active_for(ystart, etag) {
                    activematch = Some(Rc::clone(&e));
                }
                let yb = e.curve.get_y_bot();
                if yb > furthesty {
                    longestmatch = Rc::clone(&e);
                    furthesty = yb;
                }
                cur += 1;
                if cur >= right {
                    break;
                }
                e = Rc::clone(&edges[idx(cur)]);
                if e.get_equivalence() != eq {
                    break;
                }
            }
            cur -= 1;
            if op.get_state() == origstate {
                etag = ETAG_IGNORE;
            } else {
                e = activematch.unwrap_or(longestmatch);
            }
        } else {
            etag = op.classify(&e);
        }
        if etag != ETAG_IGNORE {
            e.record(yend, etag);
            links.push(CurveLink::new(Rc::clone(&e.curve), ystart, yend, etag));
        }
        cur += 1;
    }
}

/// Closes paired open chains (Java static
/// `finalizeSubCurves`).
pub(super) fn finalize_sub_curves(
    subcurves: &mut Vec<CurveLinkRef>,
    chains: &mut Vec<ChainEndRef>,
) {
    let numchains = chains.len();
    if numchains == 0 {
        return;
    }
    assert!(numchains.is_multiple_of(2), "Odd number of chains!");
    let endlist = chains.clone();
    for i in (1..numchains).step_by(2) {
        let open = &endlist[i - 1];
        let close = &endlist[i];
        if let Some(subcurve) = ChainEnd::link_to(open, close) {
            subcurves.push(subcurve);
        }
    }
    chains.clear();
}

fn get_opt<T: Clone>(v: &[T], i: i64) -> Option<T> {
    let idx = usize::try_from(i).ok()?;
    v.get(idx).cloned()
}

/// Links row segments into chains (Java static
/// `resolveLinks`).
pub(super) fn resolve_links(
    subcurves: &mut Vec<CurveLinkRef>,
    chains: &mut Vec<ChainEndRef>,
    links: &[CurveLinkRef],
) {
    let numlinks = links.len();
    assert!(numlinks.is_multiple_of(2), "Odd number of new curves!");
    let linklist = links.to_vec();
    let numchains = chains.len();
    assert!(numchains.is_multiple_of(2), "Odd number of chains!");
    let endlist = chains.clone();
    chains.clear();
    let mut curchain: i64 = 0;
    let mut curlink: i64 = 0;
    let mut chain: Option<ChainEndRef> = get_opt(&endlist, 0);
    let mut nextchain: Option<ChainEndRef> = get_opt(&endlist, 1);
    let mut link: Option<CurveLinkRef> = get_opt(&linklist, 0);
    let mut nextlink: Option<CurveLinkRef> = get_opt(&linklist, 1);
    while chain.is_some() || link.is_some() {
        let mut connectchains = link.is_none();
        let mut connectlinks = chain.is_none();
        if !connectchains && !connectlinks {
            let chain_ref = crate::helpers::expect_some(chain.as_ref(), "chain present");
            let link_ref = crate::helpers::expect_some(link.as_ref(), "link present");
            connectchains = curchain % 2 == 0
                && nextchain.as_ref().is_some_and(|next_ref| {
                    ChainEnd::get_x(chain_ref) == ChainEnd::get_x(next_ref)
                });
            connectlinks = curlink % 2 == 0
                && nextlink
                    .as_ref()
                    .is_some_and(|next_ref| link_x(link_ref) == link_x(next_ref));
            if !connectchains && !connectlinks {
                let cx = ChainEnd::get_x(chain_ref);
                let lx = link_x(link_ref);
                connectchains = cx < lx
                    && nextchain.as_ref().is_some_and(|next_ref| {
                        obstructs(
                            ChainEnd::get_x(next_ref),
                            lx,
                            i32::try_from(curchain).unwrap_or(0),
                        )
                    });
                connectlinks = lx < cx
                    && nextlink.as_ref().is_some_and(|next_ref| {
                        obstructs(link_x(next_ref), cx, i32::try_from(curlink).unwrap_or(0))
                    });
            }
        }
        if connectchains {
            let chain_ref = crate::helpers::expect_some(chain.clone(), "chain present");
            let nextchain_ref =
                crate::helpers::expect_some(nextchain.clone(), "next chain present");
            if let Some(subcurve) = ChainEnd::link_to(&chain_ref, &nextchain_ref) {
                subcurves.push(subcurve);
            }
            curchain += 2;
            chain = get_opt(&endlist, curchain);
            nextchain = get_opt(&endlist, curchain + 1);
        }
        if connectlinks {
            let link_ref = crate::helpers::expect_some(link.clone(), "link present");
            let nextlink_ref = crate::helpers::expect_some(nextlink.clone(), "next link present");
            let openend = ChainEnd::new(&link_ref, None);
            let closeend = ChainEnd::new(&nextlink_ref, Some(&openend));
            ChainEnd::set_other_end(&openend, &closeend);
            chains.push(openend);
            chains.push(closeend);
            curlink += 2;
            link = get_opt(&linklist, curlink);
            nextlink = get_opt(&linklist, curlink + 1);
        }
        if !connectchains && !connectlinks {
            let chain_ref = crate::helpers::expect_some(chain.clone(), "chain present");
            let link_ref = crate::helpers::expect_some(link.clone(), "link present");
            ChainEnd::add_link(&chain_ref, &link_ref);
            chains.push(chain_ref);
            curchain += 1;
            chain.clone_from(&nextchain);
            nextchain = get_opt(&endlist, curchain + 1);
            curlink += 1;
            link.clone_from(&nextlink);
            nextlink = get_opt(&linklist, curlink + 1);
        }
    }
}

fn link_x(link: &CurveLinkRef) -> f64 {
    let l = link.borrow();
    l.curve.x_for_y(l.ytop)
}

/// Connectivity obstruction test (Java
/// `obstructs`).
pub(super) fn obstructs(v1: f64, v2: f64, phase: i32) -> bool {
    if phase % 2 == 0 { v1 <= v2 } else { v1 < v2 }
}
