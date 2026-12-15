//! Member-call base-path walk (`obj.method(…)` binding sources):
//! watcher creations in order, written-prefix encoding.

use super::super::Codegen;
use super::watchers::{encode_events, parse_call_full};

impl Codegen<'_> {
    /// Walk a member-call base path: every element creates its
    /// watcher in order, but only the written prefix is encoded —
    /// a segment writes iff the root is [Bindable] (declaration
    /// member or `[Bindable]` script var) and each deeper segment
    /// resolves change events through the model. An `[index]`
    /// after a suppressed segment falls outside the slice
    /// (`None`); XML roots likewise.
    pub(super) fn member_base_walk(&self, elems: &[BaseElem]) -> Option<BaseWalk> {
        if matches!(&elems[0], BaseElem::Name(root) if self.xml_roots.contains(root)) {
            return None;
        }
        let mut chain: Vec<String> = Vec::new();
        let mut creations: Vec<BaseCreation> = Vec::new();
        let mut cur_ty: Option<String> = None;
        let mut suppressed = false;
        let mut last_written = false;
        for (i, elem) in elems.iter().enumerate() {
            match elem {
                BaseElem::Name(name) => {
                    if i == 0 && name == "this" {
                        continue;
                    }
                    let written_pos =
                        if i == 0 || (i == 1 && elems[0] == BaseElem::Name("this".into())) {
                            let written = self.members.contains_key(name)
                                || self.script_has_bindable_var(name);
                            if written {
                                cur_ty = self.members.get(name).map(|m| m.ty.clone());
                                let ev = self.root_ev(name);
                                chain.push(format!("{name}@{ev}"));
                                Some(chain.len() - 1)
                            } else {
                                suppressed = true;
                                None
                            }
                        } else if !suppressed
                            && let Some((events, next_ty)) =
                                cur_ty.as_deref().and_then(|ty| self.seg_events(ty, name))
                        {
                            let ev = encode_events(&events);
                            chain.push(format!("{name}@{ev}"));
                            cur_ty = next_ty;
                            Some(chain.len() - 1)
                        } else if !suppressed {
                            suppressed = true;
                            cur_ty = None;
                            None
                        } else {
                            None
                        };
                    last_written = written_pos.is_some();
                    creations.push(BaseCreation::Seg {
                        name: name.clone(),
                        written_pos,
                    });
                }
                BaseElem::Index(expr) => {
                    if suppressed || !last_written {
                        return None;
                    }
                    chain.push(format!("[{expr}]"));
                    creations.push(BaseCreation::Ae {
                        expr: expr.clone(),
                        written_pos: Some(chain.len() - 1),
                    });
                    cur_ty = None;
                    last_written = true;
                }
            }
        }
        Some(BaseWalk {
            chain,
            creations,
            base_ty: cur_ty,
        })
    }
}

/// One base-path element of a member call: a property segment or
/// an `[index]` access.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum BaseElem {
    Name(String),
    Index(String),
}

/// One base-path watcher creation in walk order: a property
/// segment or array-element access, with the written chain
/// position when the template writes it.
#[derive(Debug, Clone)]
pub(super) enum BaseCreation {
    Seg {
        name: String,
        written_pos: Option<usize>,
    },
    Ae {
        expr: String,
        written_pos: Option<usize>,
    },
}

impl BaseCreation {
    /// Encoded chain position when the template writes this creation.
    pub(super) fn written_pos(&self) -> Option<usize> {
        match self {
            BaseCreation::Seg { written_pos, .. } | BaseCreation::Ae { written_pos, .. } => {
                *written_pos
            }
        }
    }
}

/// Result of walking a member-call base path: encoded written
/// segments plus every watcher creation (written or suppressed)
/// in creation order.
pub(super) struct BaseWalk {
    pub(super) chain: Vec<String>,
    pub(super) creations: Vec<BaseCreation>,
    /// Type of the base object after the last written segment
    /// (the `FunctionReturnWatcher` method lookup receiver).
    pub(super) base_ty: Option<String>,
}

/// Parse a member call `base.method(args…)`: base elements, method
/// name, and arguments. `this.method(…)` yields a `this` root
/// element (transparent in the walk).
pub(super) fn parse_member_call(source: &str) -> Option<(Vec<BaseElem>, String, Vec<String>)> {
    let (path, args) = parse_call_full(source)?;
    let (base, method) = path.rsplit_once('.')?;
    if !super::super::scope::is_valid_identifier(method) {
        return None;
    }
    let elems = tokenize_base(base)?;
    Some((elems, method.to_string(), args))
}

/// Tokenize a base path (`a.b[0].c`) into name/index elements.
fn tokenize_base(base: &str) -> Option<Vec<BaseElem>> {
    let mut elems = Vec::new();
    let mut rest = base;
    loop {
        let (name, tail) = match rest.find(['.', '[']) {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let name = name.trim();
        if !(super::super::scope::is_valid_identifier(name) || (elems.is_empty() && name == "this"))
        {
            return None;
        }
        elems.push(BaseElem::Name(name.trim().to_string()));
        rest = tail;
        while let Some(after) = rest.strip_prefix('[') {
            let close = after.find(']')?;
            let expr = after[..close].trim();
            if expr.is_empty()
                || expr.bytes().any(|c| {
                    !(c.is_ascii_alphanumeric()
                        || matches!(c, b'_' | b'$' | b' ' | b'%' | b'+' | b'-' | b'*' | b'/'))
                })
            {
                return None;
            }
            elems.push(BaseElem::Index(expr.to_string()));
            rest = &after[close + 1..];
        }
        if rest.is_empty() {
            return Some(elems);
        }
        rest = rest.strip_prefix('.')?;
    }
}
