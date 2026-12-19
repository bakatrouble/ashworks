//! Type-expression segment folding and cast-access outcomes
//! (split from `types` for the layout cap).

use super::tokens::ident_text;
use crate::ast::TypeExpression;
use crate::lexer::Token;

/// One segment after the first name: `.name`, `.<args>`, `::name`.
/// Indices are token positions for cast-outcome diagnostics.
pub(crate) enum Segment {
    Name(String),
    Apply(Vec<TypeExpression>),
    QualifiedName(String, usize),
    QualifiedStar(usize),
    QualifiedBracket,
}

/// Qualified-tail tracking for cast/annotation diagnostics.
pub(crate) struct QualifiedTail {
    pub(crate) tail: String,
    pub(crate) ns: String,
    pub(crate) name: String,
    pub(crate) name_idx: usize,
    pub(crate) star_idx: Option<usize>,
    pub(crate) bracket: bool,
    pub(crate) applied: bool,
}

/// Folds segments into `(base, args, qualified)`; the tail is the
/// trailing dotted segment after `::` (empty if bare). Cast-mode
/// Access outcomes (mirrors hand `cast_access_outcome`): bracket
/// and non-config tails report the qualifier, star reports `*`,
/// config tails report the name unless defined (consts defer to
/// semantics coercion, reference-like defines stay silent).
pub(crate) fn cast_access(
    tail: &QualifiedTail,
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

pub(crate) fn fold_segments(
    tok: &Token,
    segments: Vec<Segment>,
) -> (String, Vec<TypeExpression>, Option<QualifiedTail>) {
    let mut base = ident_text(tok).to_string();
    let mut last_seg = base.clone();
    let mut args = Vec::new();
    let mut qualified: Option<QualifiedTail> = None;
    for seg in segments {
        match seg {
            Segment::Name(name) => {
                base.push('.');
                if let Some(q) = &mut qualified {
                    q.tail.clone_from(&name);
                } else {
                    last_seg.clone_from(&name);
                }
                base.push_str(&name);
            }
            Segment::Apply(a) => {
                if let Some(q) = &mut qualified {
                    q.applied = true;
                }
                args = a;
            }
            Segment::QualifiedName(name, idx) => {
                base.push_str("::");
                base.push_str(&name);
                qualified = Some(QualifiedTail {
                    tail: String::new(),
                    ns: last_seg.clone(),
                    name: name.clone(),
                    name_idx: idx,
                    star_idx: None,
                    bracket: false,
                    applied: false,
                });
                last_seg = name;
            }
            Segment::QualifiedStar(idx) => {
                base.push_str("::*");
                qualified = Some(QualifiedTail {
                    tail: String::new(),
                    ns: last_seg.clone(),
                    name: String::new(),
                    name_idx: idx,
                    star_idx: Some(idx),
                    bracket: false,
                    applied: false,
                });
            }
            Segment::QualifiedBracket => {
                base.push_str("::[]");
                qualified = Some(QualifiedTail {
                    tail: String::new(),
                    ns: last_seg.clone(),
                    name: String::new(),
                    name_idx: 0,
                    star_idx: None,
                    bracket: true,
                    applied: false,
                });
            }
        }
    }
    (base, args, qualified)
}
