//! Member-call creation simulation, split from `sim` for the
//! 400-line layout cap: base-path creations, the
//! `FunctionReturnWatcher` id, and argument roots in Java
//! creation order (`DataBindingFirstPassEvaluator`).

use super::super::Codegen;
use super::member_call::BaseCreation;
use super::sim::{Sim, bare_identifiers, is_bare_literal};

impl Codegen<'_> {
    /// Member-call creation walk: base-path watchers in order,
    /// then the `FunctionReturnWatcher` consumes one id (written
    /// as a segment for style/`[Bindable]` methods), then argument
    /// dependencies as roots. Encoded segments come from
    /// `BaseWalk::encode` (effective-written rule).
    pub(super) fn sim_member_call(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        elems: &[super::member_call::BaseElem],
        method: &str,
        args: &[String],
    ) -> Option<()> {
        let walk = self.member_base_walk(elems)?;
        let fr_seg = self.member_fr_segment(&walk, elems, method, args);
        let (mut annotated, positions) = walk.encode(fr_seg.as_deref());
        let mut deps: Vec<(usize, Vec<String>)> = Vec::new();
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
                    // Root watcher keyed `Class.property` (see
                    // `sim_plain`'s static special case): dedupe by
                    // the encoded segment base.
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
                        deps.push((bid, vec![format!("{seg}:{rid}")]));
                    }
                    if is_bare_literal(expr) {
                        sim.fresh();
                    }
                    parent = Some(ae_id);
                }
            }
        }
        if fr_seg.is_some() {
            let id = sim.fresh();
            if let Some(last) = annotated.last_mut() {
                *last = format!("{last}:{id}");
            }
        } else {
            sim.fresh();
        }
        if !annotated.is_empty() {
            out.push((bid, annotated));
        }
        out.extend(deps);
        for arg in args {
            self.sim_source(sim, out, bid, arg)?;
        }
        Some(())
    }
}
