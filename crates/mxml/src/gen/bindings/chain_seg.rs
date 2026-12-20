//! Classified chain segments for cast/call-result encoding
//! (`cast_chains.rs`): effective-written encoding over segment
//! infos, with raw (already-encoded) segments counting as
//! written descendants.

use super::seg_info::{SegInfo, encode_seg};
use super::watchers_extra::{classpw_segment, escape_eval, static_segment, suppressed_key_segment};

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
