//! Chain builders for cast and call-result sources (see
//! `casts.rs` for the cast-branch rules): suffix-token walks,
//! effective-written chain encoding, and inner-expression chains.

use super::super::Codegen;
use super::casts::{SuffixTok, parse_call_head};
use super::member_call::tokenize_base;
use super::seg_info::{SegInfo, encode_seg};
use super::watchers_extra::{FrInfo, fr_segment};

/// One already-classified chain segment for effective encoding.
#[derive(Debug, Clone)]
pub(super) enum ChainSeg {
    Pw(String, SegInfo),
    Ae(String),
    /// Already-encoded segment (an FR segment string).
    Raw(String),
}

/// Encode a linear chain applying the effective-written rule
/// (see `effective_flags`; FR/raw descendants count as written,
/// AE segments never cause a parent write).
pub(super) fn encode_chain(segs: &[ChainSeg]) -> Vec<String> {
    let infos: Vec<&SegInfo> = segs
        .iter()
        .filter_map(|s| match s {
            ChainSeg::Pw(_, info) => Some(info),
            _ => None,
        })
        .collect();
    // Effective flags over Pw segments in chain order, seeded by
    // any Raw descendant after them: compute per Pw from the back,
    // with Raw/Ae segments transparent to the descendant flag.
    let mut eff: Vec<bool> = vec![false; segs.len()];
    let mut descendant = false;
    let mut pw_flags: Vec<bool> = vec![false; infos.len()];
    {
        let mut idx = infos.len();
        for (i, seg) in segs.iter().enumerate().rev() {
            match seg {
                ChainSeg::Pw(_, info) => {
                    idx -= 1;
                    pw_flags[idx] = !info.suppressed || descendant;
                    descendant = pw_flags[idx];
                    eff[i] = pw_flags[idx];
                }
                ChainSeg::Ae(_) => eff[i] = true,
                ChainSeg::Raw(_) => {
                    eff[i] = true;
                    descendant = true;
                }
            }
        }
    }
    segs.iter()
        .enumerate()
        .map(|(i, seg)| match seg {
            ChainSeg::Pw(name, info) => encode_seg(name, info, eff[i]),
            ChainSeg::Ae(expr) => format!("[{expr}]"),
            ChainSeg::Raw(s) => s.clone(),
        })
        .collect()
}

impl Codegen<'_> {
    /// Walk suffix tokens onto a chain under receiver type `ty`
    /// (updated in place), appending argument chains to `extras`.
    pub(super) fn append_suffixes(
        &self,
        segs: &mut Vec<ChainSeg>,
        extras: &mut Vec<Vec<String>>,
        ty: &mut Option<String>,
        toks: &[SuffixTok],
    ) -> Option<()> {
        let mut parent_operation = false;
        let mut prev_pw_suppressed = false;
        for (ti, tok) in toks.iter().enumerate() {
            match tok {
                SuffixTok::Seg(name) => {
                    let info = self.seg_info(ty.as_deref()?, name, parent_operation)?;
                    parent_operation = info.operation;
                    prev_pw_suppressed = info.suppressed;
                    ty.clone_from(&info.ty);
                    segs.push(ChainSeg::Pw(name.clone(), info));
                }
                SuffixTok::Index(expr) => {
                    if prev_pw_suppressed {
                        return None;
                    }
                    segs.push(ChainSeg::Ae(expr.clone()));
                    *ty = None;
                    parent_operation = false;
                }
                SuffixTok::Call(method, args) => {
                    let base_ty = ty.clone()?;
                    let fr_info = self.member_call_fr_info(&base_ty, method);
                    let has_following = ti + 1 < toks.len();
                    if fr_info.written() || has_following {
                        segs.push(ChainSeg::Raw(fr_segment(
                            method,
                            &fr_info,
                            &self.eval_part(args),
                        )));
                    }
                    for arg in args {
                        extras.extend(self.source_chains(arg)?);
                    }
                    *ty = self.method_return_type(&base_ty, method);
                    parent_operation = false;
                    prev_pw_suppressed = false;
                }
            }
        }
        Some(())
    }

    /// Chain segments for a cast inner expression: plain-path infos
    /// when it is one, else the single encoded chain its own
    /// `source_chains` produces (as raw segments).
    pub(super) fn cast_inner_segs(&self, inner: &str) -> Option<Vec<ChainSeg>> {
        if let Some(infos) = self.plain_seg_infos(inner) {
            return Some(
                infos
                    .into_iter()
                    .map(|(name, info)| ChainSeg::Pw(name, info))
                    .collect(),
            );
        }
        let chains = self.source_chains(inner)?;
        if chains.len() != 1 {
            return None;
        }
        Some(
            chains
                .into_iter()
                .next()
                .unwrap_or_default()
                .into_iter()
                .map(ChainSeg::Raw)
                .collect(),
        )
    }

    /// Watcher chains for a cast source (see module doc).
    pub(super) fn cast_source_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let prefix = self.parse_cast_prefix(source)?;
        if prefix.rest.trim().is_empty() {
            return self.source_chains(&prefix.inner);
        }
        let toks = Self::parse_suffixes(&prefix.rest)?;
        let mut segs = self.cast_inner_segs(&prefix.inner)?;
        let mut extras: Vec<Vec<String>> = Vec::new();
        self.append_suffixes(&mut segs, &mut extras, &mut Some(prefix.ty), &toks)?;
        let mut out = vec![encode_chain(&segs)];
        out.extend(extras);
        Some(out)
    }

    /// Watcher chains for a call result with trailing member
    /// access (`fn(…).seg…`, `base.method(…).seg…`).
    pub(super) fn call_result_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let (path, args, rest) = parse_call_head(source)?;
        if rest.trim().is_empty() || self.cast_type_for(&path).is_some() {
            return None;
        }
        if super::watchers::is_builtin_call_path(&path) {
            return None;
        }
        let toks = Self::parse_suffixes(&rest)?;
        let mut extras: Vec<Vec<String>> = Vec::new();
        let (mut segs, mut ret_ty) = if let Some((base, method)) = path.rsplit_once('.') {
            let elems = tokenize_base(base)?;
            let walk = self.member_base_walk(&elems)?;
            let fr_info = self.member_fr_info_for(&walk, &elems, method);
            let base_ty = walk.base_ty.clone();
            let mut segs: Vec<ChainSeg> = walk
                .creations
                .iter()
                .map(|c| match c {
                    super::member_call::BaseCreation::Seg { name, info } => {
                        ChainSeg::Pw(name.clone(), info.clone())
                    }
                    super::member_call::BaseCreation::Ae { expr } => ChainSeg::Ae(expr.clone()),
                })
                .collect();
            segs.push(ChainSeg::Raw(fr_segment(
                method,
                &fr_info,
                &self.eval_part(&args),
            )));
            let ret_ty = base_ty
                .as_deref()
                .and_then(|ty| self.method_return_type(ty, method));
            (segs, ret_ty)
        } else {
            let fr_info = self.bare_call_fr_info(&path);
            let segs = vec![ChainSeg::Raw(fr_segment(
                &path,
                &fr_info,
                &self.eval_part(&args),
            ))];
            let ret_ty = self.method_return_type(&self.root_class, &path);
            (segs, ret_ty)
        };
        for arg in &args {
            extras.extend(self.source_chains(arg)?);
        }
        self.append_suffixes(&mut segs, &mut extras, &mut ret_ty, &toks)?;
        let mut out = vec![encode_chain(&segs)];
        out.extend(extras);
        Some(out)
    }

    /// FR facts for a member call (shared by the segment and
    /// call-result builders).
    pub(super) fn member_fr_info_for(
        &self,
        walk: &super::member_call::BaseWalk,
        elems: &[super::member_call::BaseElem],
        method: &str,
    ) -> FrInfo {
        if elems.len() == 1 && elems[0] == super::member_call::BaseElem::Name("this".to_string()) {
            self.bare_call_fr_info(method)
        } else if let Some(ty) = walk.base_ty.as_deref() {
            self.member_call_fr_info(ty, method)
        } else {
            FrInfo::default()
        }
    }
}
