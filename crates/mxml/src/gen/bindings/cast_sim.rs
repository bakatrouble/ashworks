//! Creation-order id simulation for cast and call-result sources
//! (companions to `casts.rs`): inner creations first, then the
//! cast/call `FunctionReturnWatcher` creation, argument roots,
//! and trailing segment creations under the FR watcher. Chain
//! annotation lives in `cast_sim_chain.rs`.

use super::super::Codegen;
use super::cast_sim_chain::{Ev, last_explicit_id, sim_suffix_evs};
use super::casts::{SuffixTok, parse_call_head, unwrap_parens};
use super::sim::{Sim, bare_identifiers, is_bare_literal};
use super::watchers_extra::{FrInfo, SegInfo, fr_segment_classed};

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
        let inner = unwrap_parens(&prefix.inner);
        if self
            .repeater_source(inner, &sim.cur_dest_parents.clone())
            .is_some()
        {
            // Repeater inner: its item watcher parents the
            // trailing segments (`setupRepeaterWatchers`).
            let start = out.len();
            self.sim_repeater(sim, out, bid, inner)?;
            if out.len() == start {
                return None;
            }
            let parent = last_explicit_id(&out[start].1)?;
            return self.sim_suffix_append(
                sim,
                out,
                bid,
                start,
                parent,
                Some(prefix.ty.clone()),
                &toks,
                false,
            );
        }
        if let Some(infos) = self.plain_seg_infos(inner) {
            return self.sim_cast_plain(sim, out, bid, infos, &prefix.ty, &toks);
        }
        if let Some((path, args, rest)) = parse_call_head(inner)
            && rest.trim().is_empty()
            && self.cast_type_for(&path).is_none()
            && !super::watchers::is_builtin_call_path(&path)
        {
            // Call inner: its FR writes as the cast's parent; the
            // trailing segments resolve on the cast type under it.
            let (chain_idx, fr_id) = if let Some((base, method)) = path.rsplit_once('.') {
                let (chain_idx, fr_id, _) =
                    self.sim_member_call_head(sim, out, bid, base, method, &args)?;
                (chain_idx, fr_id)
            } else {
                self.sim_bare_call_head(sim, out, bid, &path, &args)?
            };
            return self.sim_suffix_append(
                sim,
                out,
                bid,
                chain_idx,
                fr_id,
                Some(prefix.ty.clone()),
                &toks,
                false,
            );
        }
        match self.source_chains(inner) {
            Some(chains) if chains.len() == 1 => {
                let start = out.len();
                self.sim_source(sim, out, bid, inner)?;
                if out.len() != start + 1 {
                    return None;
                }
                let parent = last_explicit_id(&out[start].1)?;
                self.sim_suffix_append(sim, out, bid, start, parent, Some(prefix.ty), &toks, false)
            }
            Some(_) => self.sim_cast_fresh(sim, out, bid, &prefix, &toks),
            None => None,
        }
    }

    /// Fresh class-rooted trailing chain simulation for a cast
    /// whose inner expression left several roots (or none): inner
    /// creations first, then the class-rooted first segment or the
    /// classed root FR (see `cast_chains::fresh_cast_chain`).
    fn sim_cast_fresh(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        prefix: &super::casts::CastPrefix,
        toks: &[SuffixTok],
    ) -> Option<()> {
        self.sim_source(sim, out, bid, unwrap_parens(&prefix.inner))?;
        match &toks[0] {
            SuffixTok::Seg(name) => {
                let info = self.seg_info(&prefix.ty, name, false)?;
                let mut evs = vec![Ev::ClassPw(prefix.ty.clone(), name.clone(), info.clone())];
                let mut ty = info.ty.clone();
                self.build_suffix_evs(&mut evs, &mut ty, info.suppressed, &toks[1..], false)?;
                self.sim_evs(sim, out, bid, &evs, None)
            }
            SuffixTok::Call(method, args) => {
                let fr_info = self.member_call_fr_info(&prefix.ty, method);
                let fr_id = sim.fresh();
                let included = fr_info.written() || toks.len() > 1;
                let chain_idx = out.len();
                if included {
                    let seg = fr_segment_classed(
                        method,
                        &fr_info,
                        &self.eval_watcher_segment(args),
                        Some(&prefix.ty),
                    );
                    out.push((bid, vec![format!("{seg}:{fr_id}")]));
                }
                for arg in args {
                    self.sim_source(sim, out, bid, arg)?;
                }
                if included {
                    let ret_ty = self.method_return_type(&prefix.ty, method);
                    self.sim_suffix_append(
                        sim,
                        out,
                        bid,
                        chain_idx,
                        fr_id,
                        ret_ty,
                        &toks[1..],
                        false,
                    )
                } else {
                    Some(())
                }
            }
            SuffixTok::Index(expr) => {
                if expr.contains('.') || expr.contains('(') || toks.len() > 1 {
                    return None;
                }
                sim.fresh();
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
                Some(())
            }
        }
    }

    /// Simulation for a member call result with trailing access.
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
            let (chain_idx, fr_id, base_ty) =
                self.sim_member_call_head(sim, out, bid, base, method, &args)?;
            let ret_ty = base_ty
                .as_deref()
                .and_then(|ty| self.method_return_type(ty, method));
            self.sim_suffix_append(
                sim,
                out,
                bid,
                chain_idx,
                fr_id,
                ret_ty,
                &toks,
                source.trim().starts_with("this."),
            )
        } else {
            let (chain_idx, fr_id) = self.sim_bare_call_head(sim, out, bid, &path, &args)?;
            let ret_ty = self.method_return_type(&self.root_class.clone(), &path);
            self.sim_suffix_append(
                sim,
                out,
                bid,
                chain_idx,
                fr_id,
                ret_ty,
                &toks,
                source.trim().starts_with("this."),
            )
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
        self.build_suffix_evs(&mut evs, &mut ty, last_suppressed, toks, false)?;
        self.sim_evs(sim, out, bid, &evs, None)?;
        Some(())
    }

    /// Append suffix-token creations to the chain at `chain_idx`
    /// under parent watcher `parent` (used for encoded-inner casts
    /// and call results, whose chains already exist in `out`).
    #[expect(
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
        retain_index_ty: bool,
    ) -> Option<()> {
        let mut evs: Vec<Ev> = Vec::new();
        let mut ty = ty;
        self.build_suffix_evs(&mut evs, &mut ty, false, toks, retain_index_ty)?;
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
        retain_index_ty: bool,
    ) -> Option<()> {
        let mut parent_operation = false;
        let mut after_typed_index = false;
        for (ti, tok) in toks.iter().enumerate() {
            match tok {
                SuffixTok::Seg(name) => {
                    // Unresolvable receiver: written with null
                    // events, never suppressed (`:1030-1043`) —
                    // except after a typed `[index]`, whose
                    // unknown element type suppresses instead.
                    let info = match ty.as_deref() {
                        Some(t) => self.seg_info(t, name, parent_operation)?,
                        None if after_typed_index => SegInfo {
                            events: Vec::new(),
                            ty: None,
                            suppressed: true,
                            operation: false,
                        },
                        None => SegInfo::written(Vec::new(), None),
                    };
                    parent_operation = info.operation;
                    prev_suppressed = info.suppressed;
                    after_typed_index = false;
                    ty.clone_from(&info.ty);
                    evs.push(Ev::Pw(name.clone(), info));
                }
                SuffixTok::Index(expr) => {
                    if prev_suppressed {
                        return None;
                    }
                    evs.push(Ev::Ae(expr.clone()));
                    if retain_index_ty {
                        after_typed_index = false;
                    } else {
                        after_typed_index = ty.is_some();
                        *ty = super::plain_elements::element_type(ty.as_deref());
                        after_typed_index = after_typed_index && ty.is_none();
                    }
                    parent_operation = false;
                }
                SuffixTok::Call(method, args) => {
                    let fr_info = ty
                        .as_deref()
                        .map_or_else(FrInfo::default, |t| self.member_call_fr_info(t, method));
                    let included = fr_info.written() || ti + 1 < toks.len();
                    let seg = super::watchers_extra::fr_segment(
                        method,
                        &fr_info,
                        &self.eval_watcher_segment(args),
                    );
                    evs.push(Ev::Fr(seg, included, args.clone()));
                    *ty = ty
                        .as_deref()
                        .and_then(|t| self.method_return_type(t, method));
                    parent_operation = false;
                    prev_suppressed = false;
                    after_typed_index = false;
                }
            }
        }
        Some(())
    }
}
