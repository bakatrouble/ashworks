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
//! reference). The nested-repeater `RepeaterComponentWatcher`
//! root (`watchRootProperty`, `:1549-1555`, destination level > 1)
//! needs repeater-nesting tracking the main codegen does not have
//! yet, so single-level shapes only are covered here.

use super::super::Codegen;
use super::sim::Sim;

/// Parsed repeater source shape.
pub(super) enum RepKind {
    CurrentItem(Vec<String>),
    CurrentIndex,
}

impl Codegen<'_> {
    /// `(repeater id, kind)` when `source` is a plain dotted
    /// `rep.currentItem[…]` / `rep.currentIndex` path rooted at a
    /// `Repeater`-typed member or script var.
    pub(super) fn repeater_source(&self, source: &str) -> Option<(String, RepKind)> {
        let segs: Vec<&str> = source.trim().split('.').collect();
        if segs.len() < 2
            || segs
                .iter()
                .any(|s| !super::super::scope::is_valid_identifier(s))
        {
            return None;
        }
        let rep = segs[0];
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
        let (rep, kind) = self.repeater_source(source)?;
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
        let (rep, kind) = self.repeater_source(source)?;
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
                let mut chain = vec![
                    format!("{}:{rep_id}", self.root_seg_encode(&rep)),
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
