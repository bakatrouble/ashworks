//! Repeater binding sources (`rep.currentItem…` /
//! `rep.currentIndex`) at the watcher level. Java rewrites these
//! sources against the repeater's instances
//! (`BindingExpression.getRepeatableSourceExpression`, `:626-658`)
//! and `DataBindingFirstPassEvaluator.setupRepeaterWatchers` builds
//! `PropertyWatcher(rep)` -> `PropertyWatcher("dataProvider")`
//! (null events) -> `RepeaterItemWatcher` (`:1245-1296`), with
//! deeper segments written null under the item watcher (the
//! receiver type pushed as null, `:657-661`). `currentIndex`
//! becomes a bare `repeaterIndices[n]` access whose orphan
//! array-element watchers consume ids but write nothing
//! (`GetExpressionNode`/`LiteralNumberNode` hooks, `:531-567,
//! 599-607,1380-1399` — three per occurrence, measured against the
//! reference).
//!
//! The repeater shape only applies while the binding destination
//! sits inside that repeater (`BindingExpression.getRepeaterLevel`,
//! `:766-792`, consulted by `isRepeaterBase`, `:1101-1130`): with a
//! destination outside the repeater the source walks as a plain
//! property chain (`rep.currentItem` carries the repeater's
//! `nextRepeaterItem` bindable events). Plain roots created while
//! the destination level exceeds one become
//! `RepeaterComponentWatcher`s (`watchRootProperty`, `:1549-1555`),
//! encoded `~repComp~{name}@{events}`.

use std::collections::HashSet;

use super::super::Codegen;
use super::sim::Sim;

/// Parsed repeater source shape.
pub(super) enum RepKind {
    CurrentItem(Vec<String>),
    CurrentIndex,
}

impl Codegen<'_> {
    /// Repeater parents of a binding destination (empty for
    /// destinations outside any repeater and for the model-less
    /// two-way reverses, whose `BindingExpression` destination is
    /// null — `MxmlDocument.java:897-902`).
    pub(super) fn dest_rep_parents(&self, dest: &str) -> Vec<String> {
        self.repeatable_parents(dest).unwrap_or_default()
    }

    /// Destination context for the legacy watcher walk (see the
    /// `watch_dest_parents` field).
    pub(super) fn set_watch_dest_parents(&self, parents: Vec<String>) {
        *self.watch_dest_parents.borrow_mut() = parents;
    }

    /// `(repeater id, kind)` when `source` is a plain dotted
    /// `rep.currentItem[…]` / `rep.currentIndex` path rooted at a
    /// `Repeater`-typed member or script var that is one of the
    /// destination's repeater parents (`getRepeaterLevel(var) >= 0`,
    /// `BindingExpression.java:766-792`).
    pub(super) fn repeater_source(
        &self,
        source: &str,
        dest_parents: &[String],
    ) -> Option<(String, RepKind)> {
        let mut segs: Vec<&str> = source.trim().split('.').collect();
        if segs.first() == Some(&"this") && segs.len() > 2 {
            segs.drain(..1);
        }
        if segs.len() < 2
            || segs
                .iter()
                .any(|s| !super::super::scope::is_valid_identifier(s))
        {
            return None;
        }
        let rep = segs[0];
        if !dest_parents.iter().any(|p| p == rep) {
            return None;
        }
        let member_ty = self
            .members
            .get(rep)
            .map(|m| m.ty.clone())
            .or_else(|| self.script_var_decl(rep).and_then(|d| d.ty));
        if !member_ty.is_some_and(|ty| ty.ends_with("Repeater")) {
            return None;
        }
        match segs[1] {
            "currentIndex" if segs.len() == 2 => Some((rep.to_string(), RepKind::CurrentIndex)),
            "currentItem" => Some((
                rep.to_string(),
                RepKind::CurrentItem(
                    segs[2..]
                        .iter()
                        .map(std::string::ToString::to_string)
                        .collect(),
                ),
            )),
            _ => None,
        }
    }

    /// Watcher chains for a repeater source (see module doc).
    pub(super) fn repeater_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let parents = self.watch_dest_parents.borrow().clone();
        let (rep, kind) = self.repeater_source(source, &parents)?;
        match kind {
            RepKind::CurrentIndex => Some(Vec::new()),
            RepKind::CurrentItem(rest) => {
                let mut chain = vec![
                    format!("{rep}@{}", self.root_ev(&rep)),
                    "dataProvider@-".to_string(),
                    "~repItem~".to_string(),
                ];
                for seg in &rest {
                    chain.push(format!("{seg}@-"));
                }
                Some(vec![chain])
            }
        }
    }

    /// Creation-order simulation for a repeater source: the repeater
    /// root and its `dataProvider` child dedupe by name, the item
    /// watcher (and its descendants) are fresh per binding
    /// (`setupRepeaterWatchers` always constructs a new
    /// `RepeaterItemWatcher`, `:1274-1276`).
    pub(super) fn sim_repeater(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let parents = sim.cur_dest_parents.clone();
        let (rep, kind) = self.repeater_source(source, &parents)?;
        match kind {
            RepKind::CurrentIndex => {
                sim.fresh();
                sim.fresh();
                sim.fresh();
                Some(())
            }
            RepKind::CurrentItem(rest) => {
                let rep_id = sim.root(&rep);
                let dp_id = sim.child(rep_id, "dataProvider");
                let item_id = sim.fresh();
                let root_seg = repcomp_root_seg(sim, &rep, self.root_seg_encode(&rep));
                let mut chain = vec![
                    format!("{root_seg}:{rep_id}"),
                    format!("dataProvider@-:{dp_id}"),
                    format!("~repItem~:{item_id}"),
                ];
                let mut parent = item_id;
                for seg in &rest {
                    let id = sim.child(parent, seg);
                    chain.push(format!("{seg}@-:{id}"));
                    parent = id;
                }
                out.push((bid, chain));
                Some(())
            }
        }
    }
}

/// Root segment for a plain property root created under the
/// current binding: a `RepeaterComponentWatcher` when the root
/// was created with destination repeater level > 1
/// (`watchRootProperty`, `:1549-1555` — the kind is fixed at
/// creation, later bindings reuse the recorded root). Only
/// written plain segments (`name@ev…`) transform; suppressed
/// markers keep consuming their id silently.
pub(super) fn repcomp_root_seg(sim: &Sim, name: &str, encoded: String) -> String {
    if sim.root_is_repcomp(name) && encoded.starts_with(&format!("{name}@")) {
        format!("~repComp~{encoded}")
    } else {
        encoded
    }
}

/// Static-leaf segment (`${class?}~{name}@{events}`) rewritten
/// as a repeater-component root (`~repComp~{name}@{events}` plus
/// the `~{class}` trailer when the class slot is non-empty):
/// `watchRootProperty` creates the watcher first
/// (`DataBindingFirstPassEvaluator.java:1549-1561`), and the
/// template's class dispatch writes the RCW macro before the
/// static-property macro (`WatcherSetupUtil.vm:159-164`).
pub(super) fn repcomp_from_static(seg: &str) -> String {
    let Some(rest) = seg.strip_prefix('$') else {
        return seg.to_string();
    };
    match rest.split_once('~') {
        Some((class, name_ev)) if !class.is_empty() => format!("~repComp~{name_ev}~{class}"),
        Some((_, name_ev)) => format!("~repComp~{name_ev}"),
        None => seg.to_string(),
    }
}

/// Class-rooted segment (`%{class}~{name}@{events}`) rewritten
/// as a repeater-component root with the class trailer (see
/// [`repcomp_from_static`]).
pub(super) fn repcomp_from_classpw(seg: &str) -> String {
    let Some(rest) = seg.strip_prefix('%') else {
        return seg.to_string();
    };
    match rest.split_once('~') {
        Some((class, name_ev)) => format!("~repComp~{name_ev}~{class}"),
        None => seg.to_string(),
    }
}

/// Root-position segment for a creation walk: transforms only
/// at chain position 0 (`is_root`), children pass through.
pub(super) fn sim_root_seg(sim: &Sim, name: &str, is_root: bool, seg: String) -> String {
    if is_root {
        repcomp_root_seg(sim, name, seg)
    } else {
        seg
    }
}

/// Apply the static-root repcomp transform at one annotated
/// chain position (no-op without a position).
pub(super) fn sim_static_pos(sim: &Sim, key: &str, annotated: &mut [String], pos: Option<usize>) {
    if let Some(pos) = pos {
        annotated[pos] = sim_static_repcomp(sim, key, &annotated[pos].clone());
    }
}

/// Static root segment at a creation-time repcomp root key
/// (written `$…` segments only; suppressed markers unchanged).
pub(super) fn sim_static_repcomp(sim: &Sim, key: &str, seg: &str) -> String {
    if seg.starts_with('$') && sim.root_is_repcomp(key) {
        repcomp_from_static(seg)
    } else {
        seg.to_string()
    }
}

/// Legacy-walk root-kind tracker (`watchRootProperty` creation
/// time, `DataBindingFirstPassEvaluator.java:1549-1555`): the first
/// binding to create a root fixes its kind for later chains.
#[derive(Default)]
pub(super) struct LegacyRepcomp {
    seen: HashSet<String>,
    repcomp: HashSet<String>,
}

impl LegacyRepcomp {
    /// Record a plain root creation (model-less reverses).
    pub(super) fn note_plain_root(&mut self, root: &str) {
        self.seen.insert(root.to_string());
    }

    /// Transform one chain's first segment at destination
    /// repeater `level` (see module doc).
    pub(super) fn apply(&mut self, codegen: &Codegen<'_>, seg: String, level: usize) -> String {
        let Some(name) = seg.split('@').next() else {
            return seg;
        };
        if seg.starts_with('$') || seg.starts_with('%') {
            if self.seen.insert(name.to_string()) && level > 1 {
                self.repcomp.insert(name.to_string());
            }
            return if self.repcomp.contains(name) {
                if seg.starts_with('$') {
                    repcomp_from_static(&seg)
                } else {
                    repcomp_from_classpw(&seg)
                }
            } else {
                seg
            };
        }
        if !super::super::scope::is_valid_identifier(name) || codegen.is_xml_root(name) {
            return seg;
        }
        if self.seen.insert(name.to_string()) && level > 1 {
            self.repcomp.insert(name.to_string());
        }
        if self.repcomp.contains(name) {
            format!("~repComp~{seg}")
        } else {
            seg
        }
    }
}
