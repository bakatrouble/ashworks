//! Type-expression segment folding and cast-access outcomes
//! (split from `types` for the layout cap).

use super::tokens::ident_text;
use crate::ast::{NameSegment, TypeRef};
use crate::lexer::Token;
use ash_ids::Symbol;

/// One segment after the first name: `.name`, `.<args>`, `::name`.
/// Indices are token positions for cast-outcome diagnostics.
pub(crate) enum Segment {
    Name(Symbol),
    Apply(Vec<TypeRef>),
    QualifiedName(Symbol, usize),
    QualifiedStar(usize),
    QualifiedBracket,
}

/// Qualified-tail tracking for cast/annotation diagnostics.
pub(crate) struct QualifiedNameSuffix {
    pub(crate) tail: String,
    pub(crate) ns: String,
    pub(crate) name: String,
    pub(crate) name_idx: usize,
    pub(crate) star_idx: Option<usize>,
    pub(crate) bracket: bool,
    pub(crate) applied: bool,
}

/// Cast-mode Access outcomes (mirrors hand `cast_access_outcome`):
/// bracket and non-config tails report the qualifier, star reports
/// `*`, config tails report the name unless defined (consts defer to
/// semantics coercion, reference-like defines stay silent).
pub(crate) fn cast_access(
    tail: &QualifiedNameSuffix,
    first_name: &str,
    first_idx: usize,
    state: &super::tokens::SpikeState,
) -> Option<(usize, String)> {
    if tail.bracket {
        return Some((
            first_idx,
            format!("Access of undefined property {first_name}."),
        ));
    }
    if let Some(idx) = tail.star_idx {
        return Some((idx, "Access of undefined property *.".to_string()));
    }
    if super::config_stmt::is_config_ns(state, &tail.ns) {
        let key = (tail.ns.clone(), tail.name.clone());
        if state.defines.consts.contains_key(&key) || state.defines.splices.contains_key(&key) {
            None
        } else {
            Some((
                tail.name_idx,
                format!("Access of undefined property {}.", tail.name),
            ))
        }
    } else {
        Some((
            first_idx,
            format!("Access of undefined property {first_name}."),
        ))
    }
}

/// Folds segments into `(name parts, apply args, qualified)`; the
/// apply args are the last `.<…>` segment's arguments (mirroring the
/// historical `(base, args)` fold, where a later dotted segment
/// after an apply extended the base path). The tail is the trailing
/// dotted segment after `::` (empty if bare).
pub(crate) fn fold_segments(
    tok: &Token,
    segments: Vec<Segment>,
) -> (Vec<NameSegment>, Vec<TypeRef>, Option<QualifiedNameSuffix>) {
    let first = ident_text(tok);
    let mut parts = vec![NameSegment::Segment(first)];
    let mut last_seg = first;
    let mut args = Vec::new();
    let mut qualified: Option<QualifiedNameSuffix> = None;
    for seg in segments {
        match seg {
            Segment::Name(name) => {
                parts.push(NameSegment::Segment(name));
                if let Some(q) = &mut qualified {
                    q.tail = name.as_str().to_string();
                } else {
                    last_seg = name;
                }
            }
            Segment::Apply(a) => {
                if let Some(q) = &mut qualified {
                    q.applied = true;
                }
                args = a;
            }
            Segment::QualifiedName(name, idx) => {
                parts.push(NameSegment::Qualified(name));
                qualified = Some(QualifiedNameSuffix {
                    tail: String::new(),
                    ns: last_seg.as_str().to_string(),
                    name: name.as_str().to_string(),
                    name_idx: idx,
                    star_idx: None,
                    bracket: false,
                    applied: false,
                });
                last_seg = name;
            }
            Segment::QualifiedStar(idx) => {
                parts.push(NameSegment::QualifiedStar);
                qualified = Some(QualifiedNameSuffix {
                    tail: String::new(),
                    ns: last_seg.as_str().to_string(),
                    name: String::new(),
                    name_idx: idx,
                    star_idx: Some(idx),
                    bracket: false,
                    applied: false,
                });
            }
            Segment::QualifiedBracket => {
                parts.push(NameSegment::QualifiedBracket);
                qualified = Some(QualifiedNameSuffix {
                    tail: String::new(),
                    ns: last_seg.as_str().to_string(),
                    name: String::new(),
                    name_idx: 0,
                    star_idx: None,
                    bracket: true,
                    applied: false,
                });
            }
        }
    }
    (parts, args, qualified)
}
