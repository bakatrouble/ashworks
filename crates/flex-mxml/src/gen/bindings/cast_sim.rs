//! Creation-order id simulation for cast and call-result sources
//! (companions to `casts.rs`): inner creations first, then the
//! cast/call `FunctionReturnWatcher` creation, argument roots,
//! and trailing segment creations under the FR watcher.

use super::super::Codegen;
use super::casts::{SuffixTok, parse_call_head};
use super::sim::{Sim, bare_identifiers, is_bare_literal};
use super::watchers_extra::{SegInfo, encode_seg, fr_segment};

/// One creation in a cast/call-result walk.
enum Ev {
    Pw(String, SegInfo),
    Ae(String),
    Fr(String, bool, Vec<String>),
}

impl Codegen<'_> {
    /// Simulation for a cast source (see `casts.rs` module doc).
    pub(super) fn sim_cast_source(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let prefix = self.parse_cast_prefix(source)?;
        if prefix.rest.trim().is_empty() {
            return self.sim_source(sim, out, bid, &prefix.inner);
        }
        let toks = Self::parse_suffixes(&prefix.rest)?;
        if let Some(infos) = self.plain_seg_infos(&prefix.inner) {
            return self.sim_cast_plain(sim, out, bid, infos, &prefix.ty, &toks);
        }
        let start = out.len();
        self.sim_source(sim, out, bid, &prefix.inner)?;
        if out.len() != start + 1 {
            return None;
        }
        let parent = last_explicit_id(&out[start].1)?;
        self.sim_suffix_append(sim, out, bid, start, parent, Some(prefix.ty), &toks)
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "sim walk state (sim/out/bid) plus call shape (base/method/args/toks) is the natural grouping here"
    )]
    fn sim_call_result_member(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        base: &str,
        method: &str,
        args: &[String],
        toks: &[SuffixTok],
    ) -> Option<()> {
        let elems = super::member_call::tokenize_base(base)?;
        let walk = self.member_base_walk(&elems)?;
        let fr_info = self.member_fr_info_for(&walk, &elems, method);
        let base_ty = walk.base_ty.clone();
        let fr_seg = fr_segment(method, &fr_info, &self.eval_part(args));
        let (mut annotated, positions) = walk.encode(Some(&fr_seg));
        let mut parent: Option<usize> = None;
        for (ci, creation) in walk.creations.iter().enumerate() {
            match creation {
                super::member_call::BaseCreation::Seg { name, .. } => {
                    let id = match parent {
                        None => sim.root(name),
                        Some(p) => sim.child(p, name),
                    };
                    if let Some(pos) = positions[ci] {
                        annotated[pos] = format!("{}:{id}", annotated[pos]);
                    }
                    parent = Some(id);
                }
                super::member_call::BaseCreation::Ae { expr } => {
                    let ae_id = sim.fresh();
                    if let Some(pos) = positions[ci] {
                        annotated[pos] = format!("{}:{ae_id}", annotated[pos]);
                    }
                    for ident in bare_identifiers(expr) {
                        let rid = sim.root(&ident);
                        let seg = self.root_seg_encode(&ident);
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
        let ret_ty = base_ty
            .as_deref()
            .and_then(|ty| self.method_return_type(ty, method));
        self.sim_suffix_append(sim, out, bid, chain_idx, fr_id, ret_ty, toks)
    }

    /// Simulation for a call result with trailing access.
    pub(super) fn sim_call_result(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let (path, args, rest) = parse_call_head(source)?;
        if rest.trim().is_empty() || self.cast_type_for(&path).is_some() {
            return None;
        }
        if super::watchers::is_builtin_call_path(&path) {
            return None;
        }
        let toks = Self::parse_suffixes(&rest)?;
        if let Some((base, method)) = path.rsplit_once('.') {
            self.sim_call_result_member(sim, out, bid, base, method, &args, &toks)
        } else {
            let fr_info = self.bare_call_fr_info(&path);
            let fr_seg = fr_segment(&path, &fr_info, &self.eval_part(&args));
            let fr_id = sim.fresh();
            let chain_idx = out.len();
            out.push((bid, vec![format!("{fr_seg}:{fr_id}")]));
            for arg in &args {
                self.sim_source(sim, out, bid, arg)?;
            }
            let ret_ty = self.method_return_type(&self.root_class.clone(), &path);
            self.sim_suffix_append(sim, out, bid, chain_idx, fr_id, ret_ty, &toks)
        }
    }

    /// Cast simulation with a plain-path inner expression.
    fn sim_cast_plain(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        infos: Vec<(String, SegInfo)>,
        cast_ty: &str,
        toks: &[SuffixTok],
    ) -> Option<()> {
        let mut evs: Vec<Ev> = infos
            .into_iter()
            .map(|(name, info)| Ev::Pw(name, info))
            .collect();
        let mut ty: Option<String> = Some(cast_ty.to_string());
        let last_suppressed = matches!(evs.last(), Some(Ev::Pw(_, i)) if i.suppressed);
        self.build_suffix_evs(&mut evs, &mut ty, last_suppressed, toks)?;
        self.sim_evs(sim, out, bid, &evs, None)?;
        Some(())
    }

    /// Append suffix-token creations to the chain at `chain_idx`
    /// under parent watcher `parent` (used for encoded-inner casts
    /// and call results, whose chains already exist in `out`).
    #[allow(
        clippy::too_many_arguments,
        reason = "sim walk state (sim/out/bid) plus chain location (index/parent/type) is the natural grouping here"
    )]
    fn sim_suffix_append(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        chain_idx: usize,
        parent: usize,
        ty: Option<String>,
        toks: &[SuffixTok],
    ) -> Option<()> {
        let mut evs: Vec<Ev> = Vec::new();
        let mut ty = ty;
        self.build_suffix_evs(&mut evs, &mut ty, false, toks)?;
        sim_suffix_evs(self, sim, out, bid, chain_idx, parent, &evs)
    }

    /// Extend `evs` with the creations for suffix tokens under
    /// receiver type `ty` (updated in place).
    fn build_suffix_evs(
        &self,
        evs: &mut Vec<Ev>,
        ty: &mut Option<String>,
        mut prev_suppressed: bool,
        toks: &[SuffixTok],
    ) -> Option<()> {
        let mut parent_operation = false;
        for (ti, tok) in toks.iter().enumerate() {
            match tok {
                SuffixTok::Seg(name) => {
                    let info = self.seg_info(ty.as_deref()?, name, parent_operation)?;
                    parent_operation = info.operation;
                    prev_suppressed = info.suppressed;
                    ty.clone_from(&info.ty);
                    evs.push(Ev::Pw(name.clone(), info));
                }
                SuffixTok::Index(expr) => {
                    if prev_suppressed {
                        return None;
                    }
                    evs.push(Ev::Ae(expr.clone()));
                    *ty = None;
                    parent_operation = false;
                }
                SuffixTok::Call(method, args) => {
                    let base_ty = ty.clone()?;
                    let fr_info = self.member_call_fr_info(&base_ty, method);
                    let included = fr_info.written() || ti + 1 < toks.len();
                    let seg = fr_segment(method, &fr_info, &self.eval_part(args));
                    evs.push(Ev::Fr(seg, included, args.clone()));
                    *ty = self.method_return_type(&base_ty, method);
                    parent_operation = false;
                    prev_suppressed = false;
                }
            }
        }
        Some(())
    }

    /// Annotate a fresh chain from creations (cast-plain path):
    /// `parent` is the starting parent watcher id when the chain
    /// continues an existing one (`None` for a plain inner path,
    /// whose first segment is a root).
    fn sim_evs(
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
                    annotated.push(format!("{}:{id}", encode_seg(name, info, effs[i])));
                    parent = Some(id);
                }
                Ev::Ae(expr) => {
                    let ae_id = sim.fresh();
                    annotated.push(format!("[{expr}]:{ae_id}"));
                    for ident in bare_identifiers(expr) {
                        let rid = sim.root(&ident);
                        let seg = self.root_seg_encode(&ident);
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
fn sim_suffix_evs(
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
            Ev::Ae(expr) => {
                let ae_id = sim.fresh();
                out[chain_idx].1.push(format!("[{expr}]:{ae_id}"));
                for ident in bare_identifiers(expr) {
                    let rid = sim.root(&ident);
                    let seg = codegen.root_seg_encode(&ident);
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
            Ev::Pw(_, info) => {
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

fn last_explicit_id(chain: &[String]) -> Option<usize> {
    let last = chain.last()?;
    let suffix = last.rsplit_once(':')?.1;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}
