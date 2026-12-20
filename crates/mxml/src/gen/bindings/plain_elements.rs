//! Plain paths with mid-path `[index]` accesses
//! (`items[0].length`, `items[aStr.length].text`): the index sits
//! in a `GetExpressionNode` (`DataBindingFirstPassEvaluator.java:
//! 531-567`) wherever it appears, creating an `ArrayElementWatcher`
//! plus, for a bare-literal index, an orphan watcher from the
//! literal hook (`LiteralNumberNode` `:599-607`); following
//! segments resolve on the element type (unknown for `Array`,
//! the parameter for `Vector.<T>`), suppressing when the element
//! type is unknown — the same fallback the member-call base walk
//! uses (`member_call.rs`). An `[index]` under a suppressed
//! parent still creates its watcher but never writes
//! (`ArrayElementWatcher.java:43-54`), encoded as a silent
//! suppressed segment. A `this.`-rooted path keeps the
//! pre-index type for later segments (`getRef` recurses through
//! the null-ref indexed member to the `this` member slot,
//! `:1054-1099`). Static-class roots (`Helper.arr[0]`) create
//! their root watcher keyed `Class.property`
//! (`watchRootProperty` `:1526-1567`); the class identifier
//! itself creates nothing (`isStaticReference` `:1163-1179`).

use super::super::Codegen;
use super::member_call::BaseElem;
use super::sim::Sim;
use super::watchers::split_plain_path;
use super::watchers_extra::{
    SegInfo, effective_flags, encode_seg, escape_eval, static_segment, suppressed_key_segment,
};

/// Tokenize a plain dotted path with `[index]` elements wherever
/// they sit. Index expressions may be dotted paths, calls, or
/// operators (nested brackets stay outside the slice). Returns
/// the elements (a leading `this.` dropped) and whether the
/// path was `this`-rooted.
pub(super) fn tokenize_plain_elements(source: &str) -> Option<(Vec<BaseElem>, bool)> {
    let mut rest = source.trim();
    let mut elems: Vec<BaseElem> = Vec::new();
    let mut started = false;
    let mut had_this = false;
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
            // Transparent for creation, kept as a flag for the
            // `getRef` pre-index-type rule below.
            had_this = true;
        } else if super::super::scope::is_valid_identifier(name) {
            elems.push(BaseElem::Name(name.to_string()));
        } else {
            return None;
        }
        rest = &rest[name_len..];
    }
    (!elems.is_empty()).then_some((elems, had_this))
}

/// Receiver type after an `[index]` access: the element type
/// for `Vector.<T>`, unknown for `Array` (following segments
/// suppress), and the pre-index type itself otherwise — the
/// indexed member's `getRef` keeps the receiver slot type for
/// non-array receivers (`String`, `Object`, an `AbstractService`
/// operation result), so later segments resolve on it
/// (`DataBindingFirstPassEvaluator.java:1054-1099`).
pub(super) fn element_type(ty: Option<&str>) -> Option<String> {
    let ty = ty?;
    if ty == "Array" {
        return None;
    }
    if let Some(inner) = ty
        .strip_prefix("Vector.<")
        .and_then(|t| t.strip_suffix('>'))
        && !inner.is_empty()
    {
        return Some(inner.to_string());
    }
    Some(ty.to_string())
}

impl Codegen<'_> {
    /// `(qualified class, element index of the static name)` when
    /// the leading name elements form a class reference followed
    /// by a static trait (the member-walk static-base rule,
    /// `member_call.rs::class_base_qname`).
    fn static_element_prefix(&self, elems: &[BaseElem]) -> Option<(String, usize)> {
        let first = match elems.first()? {
            BaseElem::Name(name) => name.clone(),
            BaseElem::Index(_) => return None,
        };
        if self.members.contains_key(&first) || self.script_var_decl(&first).is_some() {
            return None;
        }
        let mut best = None;
        let mut joined = String::new();
        for (i, elem) in elems.iter().enumerate() {
            let BaseElem::Name(name) = elem else { break };
            if i > 0 {
                joined.push('.');
            }
            joined.push_str(name);
            let hit = if i == 0 {
                self.short_class_qname(name)
            } else {
                self.cast_type_for(&joined)
            };
            if let Some(qname) = hit
                && matches!(elems.get(i + 1), Some(BaseElem::Name(_)))
            {
                best = Some((qname, i + 1));
            }
        }
        let (qname, name_idx) = best?;
        let BaseElem::Name(name) = &elems[name_idx] else {
            return None;
        };
        self.static_seg_info(&qname, name)
            .map(|_| (qname, name_idx))
    }

    /// Encoded segments for a plain element path (legacy walk;
    /// see the module doc). `None` keeps the skeleton util.
    pub(super) fn plain_element_segs(&self, source: &str) -> Option<Vec<String>> {
        let src = source.trim().strip_prefix("this.").unwrap_or(source.trim());
        let (elems, had_this) = tokenize_plain_elements(source)?;
        let root = match elems.first()? {
            BaseElem::Name(name) => name.clone(),
            BaseElem::Index(_) => return None,
        };
        if self.is_xml_root(&root) {
            return self.xml_parts(src).map(|(chain, _)| chain);
        }
        // First creation: a plain root, or a static-class root
        // whose name element sits at `start`.
        let (start, first_info, static_qname) =
            if let Some((qname, name_idx)) = self.static_element_prefix(&elems) {
                let BaseElem::Name(name) = &elems[name_idx] else {
                    return None;
                };
                (name_idx, self.static_seg_info(&qname, name)?, Some(qname))
            } else {
                (0, self.root_seg_info(&root)?, None)
            };
        let mut infos: Vec<SegInfo> = vec![first_info];
        let mut cur_ty = infos[0].ty.clone();
        let mut parent_operation = infos[0].operation;
        for elem in elems.iter().skip(start + 1) {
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
                    infos.push(info);
                }
                BaseElem::Index(_) => {
                    if !had_this {
                        cur_ty = element_type(cur_ty.as_deref());
                    }
                    parent_operation = false;
                }
            }
        }
        let flags = effective_flags(&infos);
        let mut out = Vec::new();
        let mut idx = 0usize;
        for elem in elems.iter().skip(start) {
            match elem {
                BaseElem::Name(name) => {
                    if idx == 0
                        && let Some(qname) = &static_qname
                    {
                        out.push(if infos[0].suppressed && !flags[0] {
                            suppressed_key_segment(&format!("{qname}.{name}"))
                        } else {
                            static_segment(name, Some(qname), &infos[0].events)
                        });
                    } else {
                        out.push(encode_seg(name, &infos[idx], flags[idx]));
                    }
                    idx += 1;
                }
                BaseElem::Index(expr) => {
                    // An AE under a suppressed parent is created
                    // but never writes (`ArrayElementWatcher.java:
                    // 43-54`): encode it silent so its id is
                    // still consumed in order.
                    let prev = idx - 1;
                    if infos[prev].suppressed && !flags[prev] {
                        out.push(format!("~suppressed~[{}]", escape_eval(expr)));
                    } else {
                        out.push(format!("[{}]", escape_eval(expr)));
                    }
                }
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
        let (elems, _) = tokenize_plain_elements(source)?;
        let encoded = self.source_chain_segs(source)?;
        let static_prefix = self.static_element_prefix(&elems);
        let start = static_prefix.as_ref().map_or(0, |(_, i)| *i);
        if encoded.len() != elems.len() - start {
            return None;
        }
        let root = match elems.first()? {
            BaseElem::Name(name) => name.clone(),
            BaseElem::Index(_) => return None,
        };
        if self.is_xml_root(&root) {
            return None;
        }
        let mut annotated: Vec<String> = Vec::new();
        let mut deps: Vec<(usize, Vec<String>)> = Vec::new();
        let mut parent: Option<usize> = None;
        for (pos, elem) in elems.iter().skip(start).enumerate() {
            match elem {
                BaseElem::Name(name) => {
                    let id = match parent {
                        None => {
                            if let Some((_, name_idx)) = &static_prefix {
                                let _ = name_idx;
                                // Static root keyed `Class.property`
                                // (`sim_plain`'s static special case).
                                let key = encoded[pos]
                                    .split('@')
                                    .next()
                                    .unwrap_or(&encoded[pos])
                                    .to_string();
                                let rid = sim.root(&key);
                                let seg =
                                    super::repeater::sim_static_repcomp(sim, &key, &encoded[pos]);
                                annotated.push(format!("{seg}:{rid}"));
                                rid
                            } else {
                                let rid = sim.root(name);
                                let seg = super::repeater::repcomp_root_seg(
                                    sim,
                                    name,
                                    encoded[pos].clone(),
                                );
                                annotated.push(format!("{seg}:{rid}"));
                                rid
                            }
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
                    self.sim_index_expr(sim, &mut deps, bid, expr)?;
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

impl Codegen<'_> {
    /// Whether the element walk owns this source: the simple
    /// trailing-index splitter rejects it (mid-path index,
    /// dotted/call index expression), or it is a static-class
    /// path carrying an index (the trailing splitter cannot
    /// resolve the class root).
    pub(super) fn needs_element_walk(&self, source: &str) -> bool {
        let Some((elems, _)) = tokenize_plain_elements(source) else {
            return false;
        };
        split_plain_path(source.trim()).is_none()
            || (elems.iter().any(|e| matches!(e, BaseElem::Index(_)))
                && self.static_element_prefix(&elems).is_some())
    }
}
