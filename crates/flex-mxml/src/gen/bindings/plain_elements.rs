//! Plain paths with mid-path `[index]` accesses
//! (`items[0].length`, `items[aStr.length].text`): the index sits
//! in a `GetExpressionNode` (`DataBindingFirstPassEvaluator.java:
//! 531-567`) wherever it appears, creating an `ArrayElementWatcher`
//! plus, for a bare-literal index, an orphan watcher from the
//! literal hook (`LiteralNumberNode` `:599-607`); following
//! segments resolve on the element type (unknown for `Array`,
//! the parameter for `Vector.<T>`), suppressing when the element
//! type is unknown — the same fallback the member-call base walk
//! uses (`member_call.rs`).

use super::super::Codegen;
use super::member_call::BaseElem;
use super::sim::Sim;
use super::watchers::split_plain_path;
use super::watchers_extra::{SegInfo, effective_flags, encode_seg, escape_eval};

/// Tokenize a plain dotted path with `[index]` elements wherever
/// they sit. Index expressions may be dotted paths, calls, or
/// operators (nested brackets stay outside the slice).
pub(super) fn tokenize_plain_elements(source: &str) -> Option<Vec<BaseElem>> {
    let mut rest = source.trim();
    let mut elems: Vec<BaseElem> = Vec::new();
    let mut started = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            if !started {
                return None;
            }
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix('[') {
            if elems.is_empty() {
                return None;
            }
            let close = after.find(']')?;
            let expr = after[..close].trim();
            if expr.is_empty() || expr.contains('[') {
                return None;
            }
            elems.push(BaseElem::Index(expr.to_string()));
            rest = &after[close + 1..];
            continue;
        }
        let name_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
            .unwrap_or(rest.len());
        let name = &rest[..name_len];
        started = true;
        if elems.is_empty() && name == "this" && rest[name_len..].starts_with('.') {
            // Transparent: the selector after `this.` is the root.
        } else if super::super::scope::is_valid_identifier(name) {
            elems.push(BaseElem::Name(name.to_string()));
        } else {
            return None;
        }
        rest = &rest[name_len..];
    }
    (!elems.is_empty()).then_some(elems)
}

/// Element type after an `[index]` access on a `ty`-typed receiver.
fn element_type(ty: Option<&str>) -> Option<String> {
    let ty = ty?;
    let inner = ty.strip_prefix("Vector.<")?.strip_suffix('>')?;
    (!inner.is_empty()).then(|| inner.to_string())
}

impl Codegen<'_> {
    /// Encoded segments for a plain element path (legacy walk;
    /// see the module doc). `None` keeps the skeleton util.
    pub(super) fn plain_element_segs(&self, source: &str) -> Option<Vec<String>> {
        let src = source.trim().strip_prefix("this.").unwrap_or(source.trim());
        let elems = tokenize_plain_elements(source)?;
        let root = match elems.first()? {
            BaseElem::Name(name) => name.clone(),
            BaseElem::Index(_) => return None,
        };
        if self.is_xml_root(&root) {
            return self.xml_parts(src).map(|(chain, _)| chain);
        }
        let root_info = self.root_seg_info(&root)?;
        let mut infos: Vec<SegInfo> = Vec::new();
        let mut name_positions: Vec<usize> = Vec::new();
        let mut cur_ty = root_info.ty.clone();
        let mut parent_operation = false;
        infos.push(root_info);
        name_positions.push(0);
        for elem in elems.iter().skip(1) {
            match elem {
                BaseElem::Name(name) => {
                    let info = match cur_ty.clone() {
                        Some(ty) => self.seg_info(&ty, name, parent_operation)?,
                        None => SegInfo {
                            events: Vec::new(),
                            ty: None,
                            suppressed: true,
                            operation: false,
                        },
                    };
                    parent_operation = info.operation;
                    cur_ty.clone_from(&info.ty);
                    name_positions.push(infos.len());
                    infos.push(info);
                }
                BaseElem::Index(_) => {
                    cur_ty = element_type(cur_ty.as_deref());
                    parent_operation = false;
                }
            }
        }
        let flags = effective_flags(&infos);
        // An `[index]` under a suppressed, not-effectively-written
        // segment never writes (`ArrayElementWatcher.java:43-54`).
        let mut name_idx = 0usize;
        for elem in &elems {
            match elem {
                BaseElem::Name(_) => name_idx += 1,
                BaseElem::Index(_) => {
                    let prev = name_idx - 1;
                    if infos[prev].suppressed && !flags[prev] {
                        return None;
                    }
                }
            }
        }
        let mut out = Vec::with_capacity(elems.len());
        let mut idx = 0usize;
        for elem in &elems {
            match elem {
                BaseElem::Name(name) => {
                    out.push(encode_seg(name, &infos[idx], flags[idx]));
                    idx += 1;
                }
                BaseElem::Index(expr) => out.push(format!("[{}]", escape_eval(expr))),
            }
        }
        Some(out)
    }

    /// Creation-order simulation for a plain element path (see
    /// [`Self::plain_element_segs`]): roots/children dedupe by
    /// name, every `[index]` is a fresh `ArrayElementWatcher`
    /// followed by its index-expression roots and the
    /// bare-literal orphan (`:531-567,599-607`).
    pub(super) fn sim_plain_elements(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let elems = tokenize_plain_elements(source)?;
        let encoded = self.source_chain_segs(source)?;
        if encoded.len() != elems.len() {
            return None;
        }
        let root = match elems.first()? {
            BaseElem::Name(name) => name.clone(),
            BaseElem::Index(_) => return None,
        };
        if self.is_xml_root(&root) {
            return None;
        }
        let mut annotated: Vec<String> = Vec::with_capacity(elems.len());
        let mut deps: Vec<(usize, Vec<String>)> = Vec::new();
        let mut parent: Option<usize> = None;
        for (pos, elem) in elems.iter().enumerate() {
            match elem {
                BaseElem::Name(name) => {
                    let id = match parent {
                        None => {
                            let rid = sim.root(name);
                            let seg =
                                super::repeater::repcomp_root_seg(sim, name, encoded[pos].clone());
                            annotated.push(format!("{seg}:{rid}"));
                            rid
                        }
                        Some(p) => {
                            let cid = sim.child(p, name);
                            annotated.push(format!("{}:{cid}", encoded[pos]));
                            cid
                        }
                    };
                    parent = Some(id);
                }
                BaseElem::Index(expr) => {
                    let ae_id = sim.fresh();
                    annotated.push(format!("{}:{ae_id}", encoded[pos]));
                    self.sim_source(sim, &mut deps, bid, expr)?;
                    if super::sim::is_bare_literal(expr) {
                        sim.fresh();
                    }
                    parent = Some(ae_id);
                }
            }
        }
        out.push((bid, annotated));
        out.extend(deps);
        Some(())
    }
}

/// Whether the simple trailing-index splitter rejects this source
/// (mid-path index, dotted/call index expression), so the element
/// walk owns it.
pub(super) fn needs_element_walk(source: &str) -> bool {
    split_plain_path(source.trim()).is_none() && tokenize_plain_elements(source).is_some()
}
