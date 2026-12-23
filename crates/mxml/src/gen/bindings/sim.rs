//! Java watcher-id simulation (`DataBindingFirstPassEvaluator`):
//! visible ids follow creation order over binding expressions
//! (forwards, fx reverses inline, attribute reverses appended),
//! including ids consumed by watchers the template never writes
//! (no-argument call `FunctionReturnWatcher`s, orphan array
//! watchers from bare-literal indices, post-XML segments). Roots
//! deduplicate by property name, same-parent children by segment
//! name; array-element watchers are always fresh; index-expression
//! identifiers become roots (the argument list resets the
//! watcher list). Segments annotate as `name@ev:id` / `[expr]:id`.

use std::collections::{HashMap, HashSet};

use super::super::Codegen;
use super::compound::parse_call;
use super::member_call::parse_member_call;
use super::watchers::is_builtin_call_path;

pub(super) struct Sim {
    next: usize,
    roots: HashMap<String, usize>,
    children: HashMap<(usize, String), usize>,
    /// Repeater parents of the binding currently being walked
    /// (Java's `currentBindingExpression` destination context) and
    /// its count: plain roots created at level > 1 become
    /// `RepeaterComponentWatcher`s (`watchRootProperty`,
    /// `DataBindingFirstPassEvaluator.java:1549-1555`), recorded in
    /// `repcomp_roots` at creation time.
    pub(super) cur_dest_parents: Vec<String>,
    cur_dest_level: usize,
    repcomp_roots: HashSet<String>,
}

impl Sim {
    pub(super) fn new() -> Self {
        Sim {
            next: 0,
            roots: HashMap::new(),
            children: HashMap::new(),
            cur_dest_parents: Vec::new(),
            cur_dest_level: 0,
            repcomp_roots: HashSet::new(),
        }
    }

    pub(super) fn fresh(&mut self) -> usize {
        let id = self.next;
        self.next += 1;
        id
    }

    pub(super) fn root(&mut self, name: &str) -> usize {
        if let Some(&id) = self.roots.get(name) {
            id
        } else {
            let id = self.fresh();
            self.roots.insert(name.to_string(), id);
            // `watchRootProperty` (`:1549-1555`): any root created
            // for a binding whose destination sits in more than one
            // repeater is a `RepeaterComponentWatcher` — plain
            // properties, static leaves, and class-rooted creations
            // alike (the kind is fixed here, at creation; encode
            // sites for XML roots never transform, matching
            // `watchExpressionStringAsXML`'s direct construction).
            if self.cur_dest_level > 1 {
                self.repcomp_roots.insert(name.to_string());
            }
            id
        }
    }

    /// Whether the named root was created as a
    /// `RepeaterComponentWatcher` (see [`Sim::root`]).
    pub(super) fn root_is_repcomp(&self, name: &str) -> bool {
        self.repcomp_roots.contains(name)
    }

    pub(super) fn child(&mut self, parent: usize, name: &str) -> usize {
        let key = (parent, name.to_string());
        if let Some(&id) = self.children.get(&key) {
            id
        } else {
            let id = self.fresh();
            self.children.insert(key, id);
            id
        }
    }
}

impl Codegen<'_> {
    /// Rebuild the watcher chains with Java creation-order ids
    /// annotated (plus index-dependency root chains). `None`
    /// (caller keeps sequential legacy numbering) for shapes the
    /// simulation does not cover.
    pub(super) fn simulate_ids(&self) -> Option<Vec<(usize, Vec<String>)>> {
        let mut sim = Sim::new();
        let mut out: Vec<(usize, Vec<String>)> = Vec::new();
        let mut bid = 0usize;
        let mut attr_reverses: Vec<usize> = Vec::new();
        for (i, b) in self.bindings.iter().enumerate() {
            // The forward binding's destination context drives both
            // repeater-source detection and root-kind creation for
            // the whole source walk (Java's
            // `currentBindingExpression`).
            let parents = self.dest_rep_parents(&b.dest_text());
            sim.cur_dest_level = parents.len();
            sim.cur_dest_parents = parents;
            let fwd = bid;
            self.sim_source(&mut sim, &mut out, fwd, &b.source_text())?;
            bid += 1;
            match b.two_way {
                super::super::TwoWayDest::FxRootOnly => {
                    // Model-less reverse (`DocumentBuilder.java:
                    // 362-367`): plain root, no repeater context.
                    sim.cur_dest_level = 0;
                    sim.cur_dest_parents = Vec::new();
                    let dest_text = b.dest_text();
                    let root = dest_text.split('.').next().unwrap_or("");
                    let id = sim.root(root);
                    let ev = self.root_ev(root);
                    out.push((bid, vec![format!("{root}@{ev}:{id}")]));
                    bid += 1;
                }
                super::super::TwoWayDest::AttrPath => attr_reverses.push(i),
                super::super::TwoWayDest::None => {}
            }
        }
        for i in attr_reverses {
            // Attribute two-way counterparts are model-less
            // (`MxmlDocument.java:897-902`): plain chains only.
            sim.cur_dest_level = 0;
            sim.cur_dest_parents = Vec::new();
            self.sim_source(&mut sim, &mut out, bid, &self.bindings[i].dest_text())?;
            bid += 1;
        }
        Some(out)
    }

    /// Creation-order walk of one binding source (or destination
    /// path), appending annotated chains to `out`.
    pub(super) fn sim_source(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let normalized = super::compound::normalize_source(source);
        let source = normalized.as_str();
        if super::watchers_extra::is_literal_source(source)
            || super::compound::is_increment_operand(source)
        {
            return Some(());
        }
        if self
            .repeater_source(source, &sim.cur_dest_parents.clone())
            .is_some()
        {
            return self.sim_repeater(sim, out, bid, source);
        }
        if self.is_xml_source(source) {
            return self.sim_xml(sim, out, bid, source);
        }
        if self.parse_cast_prefix(source).is_some() {
            return self.sim_cast_source(sim, out, bid, source);
        }
        if let Some((path, args)) = parse_call(source) {
            // Bare-identifier call: the `FunctionReturnWatcher`
            // consumes one id (unless builtin); it writes a segment
            // only for style/`[Bindable]` methods
            // (`FunctionReturnWatcher.java:43-46`); argument
            // dependencies are created as roots in order.
            if !is_builtin_call_path(&path) {
                let info = self.bare_call_fr_info(&path);
                if info.written() {
                    let id = sim.fresh();
                    out.push((
                        bid,
                        vec![format!(
                            "{}:{id}",
                            super::watchers_extra::fr_segment(
                                &path,
                                &info,
                                &self.eval_watcher_segment(&args)
                            )
                        )],
                    ));
                } else {
                    sim.fresh();
                }
            }
            for arg in &args {
                self.sim_source(sim, out, bid, arg)?;
            }
            return Some(());
        }
        if super::casts::parse_call_head(source).is_some_and(|(_, _, rest)| {
            let rest = rest.trim();
            !rest.is_empty() && (rest.starts_with('.') || rest.starts_with('['))
        }) {
            return self.sim_call_result(sim, out, bid, source);
        }
        if let Some((elems, method, args)) = parse_member_call(source) {
            return self.sim_member_call(sim, out, bid, &elems, &method, &args);
        }
        if self.source_chain_segs(source).is_some() {
            return self.sim_plain(sim, out, bid, source);
        }
        // Compound operands walk with fresh roots (binary resets
        // `:279-302`, conditional resets `:395-428`); class-name
        // operands create no watcher (`:1298-1353`).
        let parts = super::compound::split_compound_sides(source)?;
        if parts.len() == 1 {
            return None;
        }
        for part in parts {
            let part = part.trim();
            if super::watchers_extra::is_literal_source(part) || self.is_class_operand(part) {
                continue;
            }
            self.sim_source(sim, out, bid, part)?;
        }
        Some(())
    }

    /// Creation-order walk of one plain (already eligible) path:
    /// root and child creations with name deduplication, one XML
    /// segment then hidden tail creations, and the trailing
    /// `[index]` segment with its dependency roots.
    pub(super) fn sim_plain(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let normalized = super::compound::normalize_source(source);
        let source = normalized.as_str();
        if self.needs_element_walk(source) {
            return self.sim_plain_elements(sim, out, bid, source);
        }
        let source = source.strip_prefix("this.").unwrap_or(source);
        let encoded = self.source_chain_segs(source)?;
        if encoded.len() == 1 && (encoded[0].starts_with('~') || encoded[0].starts_with('$')) {
            // Suppressed static-class root or written static leaf:
            // one deduped root id (by the encoded segment base,
            // Java's `className.property` root key), no children.
            let key = encoded[0].split('@').next().unwrap_or(&encoded[0]);
            let id = sim.root(key);
            let seg = super::repeater::sim_static_repcomp(sim, key, &encoded[0]);
            out.push((bid, vec![format!("{seg}:{id}")]));
            return Some(());
        }
        let (path, index) = split_index(source)?;
        let full: Vec<&str> = path.split('.').collect();
        let root_name = full[0];
        let xml_root = self.is_xml_root(root_name);
        let mut parent = sim.root(root_name);
        // XML roots are `XMLWatcher`s built directly
        // (`watchExpressionStringAsXML:1453`), never
        // `RepeaterComponentWatcher`s; plain roots follow
        // `watchRootProperty` (`:1549-1555`).
        let root_seg = if xml_root {
            encoded[0].clone()
        } else {
            super::repeater::repcomp_root_seg(sim, root_name, encoded[0].clone())
        };
        let mut annotated = vec![format!("{root_seg}:{parent}")];
        let mut emitted = 1usize;
        for seg in &full[1..] {
            if xml_root && emitted == 1 {
                let id = sim.child(parent, seg);
                annotated.push(format!("{}:{id}", encoded[1]));
                parent = id;
                emitted = 2;
            } else if xml_root {
                sim.fresh();
            } else {
                let id = sim.child(parent, seg);
                annotated.push(format!("{}:{id}", encoded[emitted]));
                parent = id;
                emitted += 1;
            }
        }
        let mut deps: Vec<(usize, Vec<String>)> = Vec::new();
        if let Some(expr) = &index {
            if xml_root {
                // Bracket inside an XML expression creates no array
                // watcher; a bare-literal index still consumes one
                // id (the orphan from the literal hook), and
                // identifier dependencies are outside the slice.
                if !bare_identifiers(expr).is_empty() {
                    return None;
                }
                if is_bare_literal(expr) {
                    sim.fresh();
                }
            } else {
                let ae_id = sim.fresh();
                let pos = annotated.len();
                annotated.push(format!("{}:{ae_id}", encoded[pos]));
                for ident in bare_identifiers(expr) {
                    let rid = sim.root(&ident);
                    let seg = super::repeater::repcomp_root_seg(
                        sim,
                        &ident,
                        self.root_seg_encode(&ident),
                    );
                    deps.push((bid, vec![format!("{seg}:{rid}")]));
                }
                if is_bare_literal(expr) {
                    sim.fresh();
                }
            }
        }
        out.push((bid, annotated));
        out.extend(deps);
        Some(())
    }
}

/// Split a validated plain source into (dotted path, index expr),
/// mirroring `source_chain_segs`.
fn split_index(source: &str) -> Option<(String, Option<String>)> {
    match source.rsplit_once('[') {
        Some((path, rest)) => {
            let expr = rest.strip_suffix(']')?.trim();
            if expr.is_empty() {
                return None;
            }
            Some((path.to_string(), Some(expr.to_string())))
        }
        None => Some((source.to_string(), None)),
    }
}

/// Distinct bare identifiers of an index expression, in order
/// (the eligibility charset admits no dots or calls).
pub(super) fn bare_identifiers(expr: &str) -> Vec<String> {
    let chars: Vec<char> = expr.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_alphabetic() || chars[i] == '_' || chars[i] == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if !out.contains(&ident) {
                out.push(ident);
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Whether the index expression is a bare number literal.
pub(super) fn is_bare_literal(expr: &str) -> bool {
    let expr = expr.trim().strip_prefix('-').unwrap_or(expr.trim());
    !expr.is_empty()
        && expr.bytes().filter(|b| *b == b'.').count() <= 1
        && expr.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}
