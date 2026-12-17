//! Creation-list chain simulation for cast/call-result sources:
//! annotated creation walks (`Ev` lists), call-head simulations
//! shared by the cast and call-result builders, and the
//! effective-written flags over a creation list.

use super::super::Codegen;
use super::member_call::{BaseCreation, tokenize_base};
use super::sim::{Sim, bare_identifiers, is_bare_literal};
use super::watchers_extra::{
    SegInfo, classpw_segment, encode_seg, escape_eval, fr_segment, suppressed_key_segment,
};

/// One creation in a cast/call-result walk.
pub(super) enum Ev {
    Pw(String, SegInfo),
    /// Class-rooted property creation (fresh cast trailing chain).
    ClassPw(String, String, SegInfo),
    Ae(String),
    Fr(String, bool, Vec<String>),
}

impl Codegen<'_> {
    /// Simulate one member call head (`base.method(args…)`): base
    /// creations, the FR creation (classed for a bare static-class
    /// base), then argument roots. Returns the chain index in `out`,
    /// the FR watcher id, and the base receiver type.
    #[allow(
        clippy::too_many_arguments,
        reason = "sim walk state (sim/out/bid) plus call shape (base/method/args) is the natural grouping here"
    )]
    pub(super) fn sim_member_call_head(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        base: &str,
        method: &str,
        args: &[String],
    ) -> Option<(usize, usize, Option<String>)> {
        let elems = tokenize_base(base)?;
        let walk = self.member_base_walk(&elems)?;
        let base_ty = walk.base_ty.clone();
        let fr_seg = self.fr_seg_for_walk(&walk, &elems, method, args);
        let (mut annotated, positions) = walk.encode(Some(&fr_seg));
        let mut parent: Option<usize> = None;
        for (ci, creation) in walk.creations.iter().enumerate() {
            match creation {
                BaseCreation::Seg { name, .. } => {
                    let id = match parent {
                        None => sim.root(name),
                        Some(p) => sim.child(p, name),
                    };
                    if let Some(pos) = positions[ci] {
                        let seg = super::repeater::sim_root_seg(
                            sim,
                            name,
                            parent.is_none(),
                            annotated[pos].clone(),
                        );
                        annotated[pos] = format!("{seg}:{id}");
                    }
                    parent = Some(id);
                }
                BaseCreation::Static { name, .. } => {
                    let id = match parent {
                        None => {
                            let key = positions[ci]
                                .and_then(|p| annotated.get(p))
                                .map_or_else(String::new, |s| {
                                    s.split('@').next().unwrap_or(s).to_string()
                                });
                            let id = sim.root(&key);
                            super::repeater::sim_static_pos(
                                sim,
                                &key,
                                &mut annotated,
                                positions[ci],
                            );
                            id
                        }
                        Some(p) => sim.child(p, name),
                    };
                    if let Some(pos) = positions[ci] {
                        annotated[pos] = format!("{}:{id}", annotated[pos]);
                    }
                    parent = Some(id);
                }
                BaseCreation::Ae { expr } => {
                    let ae_id = sim.fresh();
                    if let Some(pos) = positions[ci] {
                        annotated[pos] = format!("{}:{ae_id}", annotated[pos]);
                    }
                    for ident in bare_identifiers(expr) {
                        let rid = sim.root(&ident);
                        let seg = super::repeater::repcomp_root_seg(
                            sim,
                            &ident,
                            self.root_seg_encode(&ident),
                        );
                        out.push((bid, vec![format!("{seg}:{rid}")]));
                    }
                    if is_bare_literal(expr) {
                        sim.fresh();
                    }
                    parent = Some(ae_id);
                }
            }
        }
        let fr_id = sim.fresh();
        if let Some(last) = annotated.last_mut() {
            *last = format!("{last}:{fr_id}");
        }
        let chain_idx = out.len();
        out.push((bid, annotated));
        for arg in args {
            self.sim_source(sim, out, bid, arg)?;
        }
        Some((chain_idx, fr_id, base_ty))
    }

    /// Simulate one bare call head (`fn(args…)`): the FR creation,
    /// then argument roots. Returns the chain index and FR id.
    pub(super) fn sim_bare_call_head(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        path: &str,
        args: &[String],
    ) -> Option<(usize, usize)> {
        let fr_seg = fr_segment(path, &self.bare_call_fr_info(path), &self.eval_part(args));
        let fr_id = sim.fresh();
        let chain_idx = out.len();
        out.push((bid, vec![format!("{fr_seg}:{fr_id}")]));
        for arg in args {
            self.sim_source(sim, out, bid, arg)?;
        }
        Some((chain_idx, fr_id))
    }

    /// Annotate a fresh chain from creations (cast-plain path):
    /// `parent` is the starting parent watcher id when the chain
    /// continues an existing one (`None` for a plain inner path,
    /// whose first segment is a root).
    pub(super) fn sim_evs(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        evs: &[Ev],
        parent: Option<usize>,
    ) -> Option<()> {
        let effs = ev_effective(evs);
        let start = out.len();
        let mut annotated: Vec<String> = Vec::new();
        let mut deps: Vec<(usize, Vec<String>)> = Vec::new();
        let mut parent = parent;
        for (i, ev) in evs.iter().enumerate() {
            match ev {
                Ev::Pw(name, info) => {
                    let id = match parent {
                        None => sim.root(name),
                        Some(p) => sim.child(p, name),
                    };
                    let seg = encode_seg(name, info, effs[i]);
                    let seg = super::repeater::sim_root_seg(sim, name, parent.is_none(), seg);
                    annotated.push(format!("{seg}:{id}"));
                    parent = Some(id);
                }
                Ev::ClassPw(class, name, info) => {
                    let id = match parent {
                        None => sim.root(&format!("{class}.{name}")),
                        Some(p) => sim.child(p, name),
                    };
                    let mut seg = if info.suppressed && !effs[i] {
                        suppressed_key_segment(&format!("{class}.{name}"))
                    } else {
                        classpw_segment(class, name, &info.events)
                    };
                    if parent.is_none()
                        && seg.starts_with('%')
                        && sim.root_is_repcomp(&format!("{class}.{name}"))
                    {
                        seg = super::repeater::repcomp_from_classpw(&seg);
                    }
                    annotated.push(format!("{seg}:{id}"));
                    parent = Some(id);
                }
                Ev::Ae(expr) => {
                    let ae_id = sim.fresh();
                    annotated.push(format!("[{}]:{ae_id}", escape_eval(expr)));
                    for ident in bare_identifiers(expr) {
                        let rid = sim.root(&ident);
                        let seg = super::repeater::repcomp_root_seg(
                            sim,
                            &ident,
                            self.root_seg_encode(&ident),
                        );
                        deps.push((bid, vec![format!("{seg}:{rid}")]));
                    }
                    if is_bare_literal(expr) {
                        sim.fresh();
                    }
                    parent = Some(ae_id);
                }
                Ev::Fr(seg, included, args) => {
                    let fr_id = sim.fresh();
                    if *included {
                        annotated.push(format!("{seg}:{fr_id}"));
                    }
                    for arg in args {
                        self.sim_source(sim, out, bid, arg)?;
                    }
                    parent = Some(fr_id);
                }
            }
        }
        out.insert(start, (bid, annotated));
        out.extend(deps);
        Some(())
    }
}

/// Append annotated suffix creations to an existing chain in `out`.
pub(super) fn sim_suffix_evs(
    codegen: &Codegen<'_>,
    sim: &mut Sim,
    out: &mut Vec<(usize, Vec<String>)>,
    bid: usize,
    chain_idx: usize,
    parent: usize,
    evs: &[Ev],
) -> Option<()> {
    let effs = ev_effective(evs);
    let mut parent = parent;
    let mut deps: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, ev) in evs.iter().enumerate() {
        match ev {
            Ev::Pw(name, info) => {
                let id = sim.child(parent, name);
                out[chain_idx]
                    .1
                    .push(format!("{}:{id}", encode_seg(name, info, effs[i])));
                parent = id;
            }
            Ev::ClassPw(class, name, info) => {
                let id = sim.child(parent, name);
                let seg = if info.suppressed && !effs[i] {
                    suppressed_key_segment(&format!("{class}.{name}"))
                } else {
                    classpw_segment(class, name, &info.events)
                };
                out[chain_idx].1.push(format!("{seg}:{id}"));
                parent = id;
            }
            Ev::Ae(expr) => {
                let ae_id = sim.fresh();
                out[chain_idx]
                    .1
                    .push(format!("[{}]:{ae_id}", escape_eval(expr)));
                for ident in bare_identifiers(expr) {
                    let rid = sim.root(&ident);
                    let seg = super::repeater::repcomp_root_seg(
                        sim,
                        &ident,
                        codegen.root_seg_encode(&ident),
                    );
                    deps.push((bid, vec![format!("{seg}:{rid}")]));
                }
                if is_bare_literal(expr) {
                    sim.fresh();
                }
                parent = ae_id;
            }
            Ev::Fr(seg, included, args) => {
                let fr_id = sim.fresh();
                if *included {
                    out[chain_idx].1.push(format!("{seg}:{fr_id}"));
                }
                for arg in args {
                    codegen.sim_source(sim, out, bid, arg)?;
                }
                parent = fr_id;
            }
        }
    }
    out.extend(deps);
    Some(())
}

/// Effective-written flags over a creation list (FR included
/// counts as a written descendant; AE never causes a parent).
fn ev_effective(evs: &[Ev]) -> Vec<bool> {
    let mut flags = vec![false; evs.len()];
    let mut descendant = false;
    for i in (0..evs.len()).rev() {
        match &evs[i] {
            Ev::Pw(_, info) | Ev::ClassPw(_, _, info) => {
                flags[i] = !info.suppressed || descendant;
                descendant = flags[i];
            }
            Ev::Ae(_) => flags[i] = true,
            Ev::Fr(_, included, _) => {
                flags[i] = *included;
                descendant = descendant || *included;
            }
        }
    }
    flags
}

pub(super) fn last_explicit_id(chain: &[String]) -> Option<usize> {
    let last = chain.last()?;
    let suffix = last.rsplit_once(':')?.1;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}
