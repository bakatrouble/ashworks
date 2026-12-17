//! Member-call base-path walk (`obj.method(…)` binding sources):
//! watcher creations in order with their `SegInfo` resolution.
//! Suppressed segments keep their resolved type for deeper
//! segments and for the `FunctionReturnWatcher` method lookup
//! (Java `pushSrcType` is suppression-independent,
//! `DataBindingFirstPassEvaluator.java:673-682`); the encoded chain
//! applies the `shouldWriteSelf` effective-written rule
//! (`PropertyWatcher.java:39-62`) once the FR outcome is known.

use super::super::Codegen;
use super::compound::parse_call_full;
use super::watchers_extra::{
    SegInfo, encode_seg, escape_eval, static_segment, suppressed_key_segment,
};

impl Codegen<'_> {
    /// Walk a member-call base path: every element creates its
    /// watcher in order. An `[index]` after a suppressed segment
    /// falls outside the slice (`None` — an `ArrayElementWatcher`
    /// under a suppressed parent never writes,
    /// `ArrayElementWatcher.java:43-54`); XML roots likewise.
    pub(super) fn member_base_walk(&self, elems: &[BaseElem]) -> Option<BaseWalk> {
        if matches!(&elems[0], BaseElem::Name(root) if self.is_xml_root(root)) {
            return None;
        }
        // Static-class base (`ClassName.method(…)` /
        // `ClassName.staticProp.method(…)`): the class identifier is a
        // static reference — its selector is never evaluated, so no
        // watcher is created for it, and the class name becomes the
        // source type (`isStaticReference` `:1163-1179`, skipped
        // selector `:688-715`, `pushSrcType` object-value branch
        // `:1214-1225`).
        let (class_qname, class_elems) = self.class_base_qname(elems).unwrap_or_default();
        let mut creations: Vec<BaseCreation> = Vec::new();
        let mut cur_ty: Option<String> = if class_elems > 0 {
            Some(class_qname.clone())
        } else {
            None
        };
        let mut parent_operation = false;
        let mut prev_self_written = false;
        for (i, elem) in elems.iter().enumerate().skip(class_elems) {
            match elem {
                BaseElem::Name(name) => {
                    if i == 0 && name == "this" {
                        prev_self_written = true;
                        continue;
                    }
                    // First segment after a static-class base naming a
                    // static trait is a root static watcher keyed
                    // `Class.property` (`watchRootProperty` `:1533-1541`,
                    // `checkForStaticProperty` `:166-173`).
                    if i == class_elems
                        && class_elems > 0
                        && let Some(info) = self.static_seg_info(&class_qname, name)
                    {
                        parent_operation = info.operation;
                        cur_ty.clone_from(&info.ty);
                        prev_self_written = !info.suppressed;
                        creations.push(BaseCreation::Static {
                            class: class_qname.clone(),
                            name: name.clone(),
                            info,
                        });
                        continue;
                    }
                    let is_root = class_elems == 0
                        && (i == 0 || (i == 1 && elems[0] == BaseElem::Name("this".into())));
                    let info = if is_root {
                        self.root_seg_info(name).unwrap_or_else(|| SegInfo {
                            events: self.doc_class_events(),
                            ty: None,
                            suppressed: true,
                            operation: false,
                        })
                    } else if let Some(ty) = cur_ty.clone() {
                        self.seg_info(&ty, name, parent_operation)
                            .unwrap_or_else(|| SegInfo {
                                events: self
                                    .component_info_for(&ty)
                                    .map_or_else(Vec::new, |info| {
                                        super::watchers_extra::class_events(&info)
                                    }),
                                ty: None,
                                suppressed: true,
                                operation: false,
                            })
                    } else {
                        SegInfo {
                            events: Vec::new(),
                            ty: None,
                            suppressed: true,
                            operation: false,
                        }
                    };
                    parent_operation = info.operation;
                    cur_ty.clone_from(&info.ty);
                    prev_self_written = !info.suppressed;
                    creations.push(BaseCreation::Seg {
                        name: name.clone(),
                        info,
                    });
                }
                BaseElem::Index(expr) => {
                    if !prev_self_written {
                        return None;
                    }
                    creations.push(BaseCreation::Ae { expr: expr.clone() });
                    cur_ty = None;
                    parent_operation = false;
                    prev_self_written = true;
                }
            }
        }
        let class_base = (class_elems > 0 && creations.is_empty()).then_some(class_qname);
        Some(BaseWalk {
            creations,
            base_ty: cur_ty,
            class_base,
        })
    }

    /// `(qualified class, segment count)` when the leading base
    /// elements form a class reference (see the walk doc): a short
    /// imported/document class name, or the longest dotted prefix the
    /// model knows as a class. A document member or script var of the
    /// same name shadows the class (ASC identifier resolution), and
    /// `this` is never a class base.
    fn class_base_qname(&self, elems: &[BaseElem]) -> Option<(String, usize)> {
        let first = match &elems[0] {
            BaseElem::Name(name) if name != "this" => name,
            _ => return None,
        };
        if self.members.contains_key(first) || self.script_var_decl(first).is_some() {
            return None;
        }
        let mut best: Option<(String, usize)> = None;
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
            if let Some(qname) = hit {
                best = Some((qname, i + 1));
            }
        }
        best
    }
}

/// One base-path element of a member call: a property segment or
/// an `[index]` access.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum BaseElem {
    Name(String),
    Index(String),
}

/// One base-path watcher creation in walk order.
#[derive(Debug, Clone)]
pub(super) enum BaseCreation {
    Seg {
        name: String,
        info: SegInfo,
    },
    /// Static-class property segment (a root watcher keyed
    /// `Class.property`, `DataBindingFirstPassEvaluator.java:1526-1567`).
    Static {
        class: String,
        name: String,
        info: SegInfo,
    },
    Ae {
        expr: String,
    },
}

/// Result of walking a member-call base path: every creation in
/// order plus the receiver type after the last segment.
pub(super) struct BaseWalk {
    pub(super) creations: Vec<BaseCreation>,
    /// Type of the base object after the last segment
    /// (the `FunctionReturnWatcher` method lookup receiver).
    pub(super) base_ty: Option<String>,
    /// Qualified class when the whole base is a static-class
    /// reference (`ClassName.method(…)` with no creations): the FR
    /// watcher carries it as its class name
    /// (`DataBindingFirstPassEvaluator.java:1425-1431`).
    pub(super) class_base: Option<String>,
}

impl BaseWalk {
    /// Encoded chain (base segments plus the FR segment when
    /// written) and each creation's position in it (`None` when the
    /// creation writes nothing). Effective-written flags run over
    /// the segment infos with the FR as a written descendant; an
    /// `[index]` creation (only reachable after a self-written
    /// segment) always writes, and never causes a parent write.
    pub(super) fn encode(&self, fr_seg: Option<&str>) -> (Vec<String>, Vec<Option<usize>>) {
        let infos: Vec<SegInfo> = self
            .creations
            .iter()
            .filter_map(|c| match c {
                BaseCreation::Seg { info, .. } | BaseCreation::Static { info, .. } => {
                    Some(info.clone())
                }
                BaseCreation::Ae { .. } => None,
            })
            .collect();
        // Seed the backward pass with the FR segment: a written FR
        // is a written descendant, so suppressed base segments
        // above it write themselves (`PropertyWatcher.java:43-62`).
        let mut flags = vec![false; infos.len()];
        let mut descendant = fr_seg.is_some();
        for i in (0..infos.len()).rev() {
            flags[i] = !infos[i].suppressed || descendant;
            descendant = flags[i];
        }
        let mut chain: Vec<String> = Vec::new();
        let mut positions: Vec<Option<usize>> = Vec::with_capacity(self.creations.len());
        let mut seg_idx = 0usize;
        for creation in &self.creations {
            match creation {
                BaseCreation::Seg { name, info } => {
                    let effective = flags[seg_idx];
                    seg_idx += 1;
                    if effective || info.suppressed {
                        positions.push(Some(chain.len()));
                        chain.push(encode_seg(name, info, effective));
                    } else {
                        positions.push(None);
                    }
                }
                BaseCreation::Static { class, name, info } => {
                    let effective = flags[seg_idx];
                    seg_idx += 1;
                    positions.push(Some(chain.len()));
                    if info.suppressed && !effective {
                        chain.push(suppressed_key_segment(&format!("{class}.{name}")));
                    } else {
                        chain.push(static_segment(name, Some(class), &info.events));
                    }
                }
                BaseCreation::Ae { expr } => {
                    positions.push(Some(chain.len()));
                    chain.push(format!("[{}]", escape_eval(expr)));
                }
            }
        }
        if let Some(seg) = fr_seg {
            chain.push(seg.to_string());
        }
        (chain, positions)
    }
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
pub(super) fn tokenize_base(base: &str) -> Option<Vec<BaseElem>> {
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
