//! Chain builders for cast and call-result sources (see
//! `casts.rs` for the cast-branch rules): suffix-token walks,
//! effective-written chain encoding, and inner-expression chains.

use super::super::Codegen;
use super::casts::{SuffixTok, parse_call_head, unwrap_parens};
use super::member_call::tokenize_base;
use super::seg_info::{SegInfo, encode_seg};
use super::watchers_extra::{
    FrInfo, classpw_segment, escape_eval, fr_segment, fr_segment_classed, static_segment,
    suppressed_key_segment,
};

/// Call-head result: `(segments, argument extras, return type)`.
type CallHead = (Vec<ChainSeg>, Vec<Vec<String>>, Option<String>);
/// Fresh cast chain result: `(trailing chain, argument extras)`.
type FreshCast = (Option<Vec<String>>, Vec<Vec<String>>);

/// One already-classified chain segment for effective encoding.
#[derive(Debug, Clone)]
pub(super) enum ChainSeg {
    Pw(String, SegInfo),
    /// Static-class property segment (root keyed `Class.property`).
    Static {
        class: String,
        name: String,
        info: SegInfo,
    },
    /// Class-rooted property segment (root keyed `Class.property`
    /// with the class name set, but a plain `PropertyWatcher`).
    ClassPw {
        class: String,
        name: String,
        info: SegInfo,
    },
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
            ChainSeg::Pw(_, info)
            | ChainSeg::Static { info, .. }
            | ChainSeg::ClassPw { info, .. } => Some(info),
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
                ChainSeg::Pw(_, info)
                | ChainSeg::Static { info, .. }
                | ChainSeg::ClassPw { info, .. } => {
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
            ChainSeg::Static { class, name, info } => {
                if info.suppressed && !eff[i] {
                    suppressed_key_segment(&format!("{class}.{name}"))
                } else {
                    static_segment(name, Some(class), &info.events)
                }
            }
            ChainSeg::ClassPw { class, name, info } => {
                if info.suppressed && !eff[i] {
                    suppressed_key_segment(&format!("{class}.{name}"))
                } else {
                    classpw_segment(class, name, &info.events)
                }
            }
            ChainSeg::Ae(expr) => format!("[{}]", escape_eval(expr)),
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
                    // An unresolvable receiver (`*` return type or an
                    // array element) pushes a null source type in
                    // Java: the watcher writes with null events and
                    // is never suppressed (`:1030-1043,1214-1242`).
                    let info = match ty.as_deref() {
                        Some(t) => self.seg_info(t, name, parent_operation)?,
                        None => SegInfo::written(Vec::new(), None),
                    };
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
                    let fr_info = ty
                        .as_deref()
                        .map_or_else(FrInfo::default, |t| self.member_call_fr_info(t, method));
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
                    *ty = ty
                        .as_deref()
                        .and_then(|t| self.method_return_type(t, method));
                    parent_operation = false;
                    prev_pw_suppressed = false;
                }
            }
        }
        Some(())
    }

    /// Chain segments + argument extras for one call head (bare or
    /// member): the FR segment always included (a trailing segment
    /// or a cast makes it write as a parent,
    /// `FunctionReturnWatcher.java:43-46`), plus the receiver type
    /// after the call.
    pub(super) fn call_head_segs(&self, path: &str, args: &[String]) -> Option<CallHead> {
        if self.cast_type_for(path).is_some() || super::watchers::is_builtin_call_path(path) {
            return None;
        }
        let mut extras = Vec::new();
        for arg in args {
            extras.extend(self.source_chains(arg)?);
        }
        let (segs, ret_ty) = if let Some((base, method)) = path.rsplit_once('.') {
            let elems = tokenize_base(base)?;
            let walk = self.member_base_walk(&elems)?;
            let fr_seg = self.fr_seg_for_walk(&walk, &elems, method, args);
            let ret_ty = walk
                .base_ty
                .as_deref()
                .and_then(|ty| self.method_return_type(ty, method));
            let mut segs: Vec<ChainSeg> = walk
                .creations
                .iter()
                .map(|c| match c {
                    super::member_call::BaseCreation::Seg { name, info } => {
                        ChainSeg::Pw(name.clone(), info.clone())
                    }
                    super::member_call::BaseCreation::Static { class, name, info } => {
                        ChainSeg::Static {
                            class: class.clone(),
                            name: name.clone(),
                            info: info.clone(),
                        }
                    }
                    super::member_call::BaseCreation::Ae { expr } => ChainSeg::Ae(expr.clone()),
                })
                .collect();
            segs.push(ChainSeg::Raw(fr_seg));
            (segs, ret_ty)
        } else {
            let fr_seg = fr_segment(path, &self.bare_call_fr_info(path), &self.eval_part(args));
            let ret_ty = self.method_return_type(&self.root_class, path);
            (vec![ChainSeg::Raw(fr_seg)], ret_ty)
        };
        Some((segs, extras, ret_ty))
    }

    /// Chain segments + extras for a cast inner expression: a plain
    /// path, a call head (its FR writes as the cast's parent), or
    /// the single encoded chain its own `source_chains` produces.
    pub(super) fn cast_inner_parts(
        &self,
        inner: &str,
    ) -> Option<(Vec<ChainSeg>, Vec<Vec<String>>)> {
        let inner = unwrap_parens(inner);
        if let Some(infos) = self.plain_seg_infos(inner) {
            return Some((
                infos
                    .into_iter()
                    .map(|(name, info)| ChainSeg::Pw(name, info))
                    .collect(),
                Vec::new(),
            ));
        }
        if let Some((path, args, rest)) = parse_call_head(inner)
            && rest.trim().is_empty()
            && let Some((segs, extras, _)) = self.call_head_segs(&path, &args)
        {
            return Some((segs, extras));
        }
        let chains = self.source_chains(inner)?;
        if chains.len() != 1 {
            return None;
        }
        Some((
            chains
                .into_iter()
                .next()
                .unwrap_or_default()
                .into_iter()
                .map(ChainSeg::Raw)
                .collect(),
            Vec::new(),
        ))
    }

    /// Fresh class-rooted trailing chain for a cast whose inner
    /// expression left the watcher list empty or with several roots
    /// (binary resets, `:279-302`): the first trailing segment is a
    /// root keyed `Class.property` with the cast type as class name
    /// (`watchRootProperty` `:1526-1567`), or a root FR carrying the
    /// cast type as its class name (`:1401-1436`).
    fn fresh_cast_chain(&self, ty: &str, toks: &[SuffixTok]) -> Option<FreshCast> {
        match &toks[0] {
            SuffixTok::Seg(name) => {
                let info = self.seg_info(ty, name, false)?;
                let mut segs = vec![ChainSeg::ClassPw {
                    class: ty.to_string(),
                    name: name.clone(),
                    info: info.clone(),
                }];
                let mut extras = Vec::new();
                let mut ty2 = info.ty.clone();
                self.append_suffixes(&mut segs, &mut extras, &mut ty2, &toks[1..])?;
                Some((Some(encode_chain(&segs)), extras))
            }
            SuffixTok::Call(method, args) => {
                let fr_info = self.member_call_fr_info(ty, method);
                let mut extras = Vec::new();
                for arg in args {
                    extras.extend(self.source_chains(arg)?);
                }
                if !fr_info.written() && toks.len() == 1 {
                    return Some((None, extras));
                }
                let mut segs = vec![ChainSeg::Raw(fr_segment_classed(
                    method,
                    &fr_info,
                    &self.eval_part(args),
                    Some(ty),
                ))];
                let mut ty2 = self.method_return_type(ty, method);
                self.append_suffixes(&mut segs, &mut extras, &mut ty2, &toks[1..])?;
                Some((Some(encode_chain(&segs)), extras))
            }
            SuffixTok::Index(expr) => {
                // Parentless array-element watcher: writes nothing
                // (no parent to write under,
                // `ArrayElementWatcher.java:43-54`) but is created;
                // index identifiers become roots (`:531-567`).
                if expr.contains('.') || expr.contains('(') || toks.len() > 1 {
                    return None;
                }
                let extras = super::sim::bare_identifiers(expr)
                    .into_iter()
                    .map(|ident| vec![self.root_seg_encode(&ident)])
                    .collect();
                Some((None, extras))
            }
        }
    }

    /// Watcher chains for a cast source (see module doc).
    pub(super) fn cast_source_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let prefix = self.parse_cast_prefix(source)?;
        if prefix.rest.trim().is_empty() {
            return self.source_chains(&prefix.inner);
        }
        let toks = Self::parse_suffixes(&prefix.rest)?;
        if let Some((mut segs, mut extras)) = self.cast_inner_parts(&prefix.inner) {
            let mut ty = Some(prefix.ty.clone());
            self.append_suffixes(&mut segs, &mut extras, &mut ty, &toks)?;
            let mut out = vec![encode_chain(&segs)];
            out.extend(extras);
            return Some(out);
        }
        let mut out = self.source_chains(unwrap_parens(&prefix.inner))?;
        let (chain, extras) = self.fresh_cast_chain(&prefix.ty, &toks)?;
        if let Some(chain) = chain {
            out.push(chain);
        }
        out.extend(extras);
        Some(out)
    }

    /// Watcher chains for a call result with trailing member
    /// access (`fn(…).seg…`, `base.method(…).seg…`).
    pub(super) fn call_result_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let (path, args, rest) = parse_call_head(source)?;
        if rest.trim().is_empty() {
            return None;
        }
        let toks = Self::parse_suffixes(&rest)?;
        let (mut segs, mut extras, mut ret_ty) = self.call_head_segs(&path, &args)?;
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
