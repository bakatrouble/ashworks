// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared base state of `GraphTargetItem` (split of
//! `GraphTargetItem.java` at the base-state seam): the fields
//! every Java subclass carries via `super(...)` constructors.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use crate::flash::helpers::hilight::highlight_data::HighlightData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE};
use crate::ir::ExprRef;

/// Shared state every target item carries (Java base-class fields).
pub struct TargetBase {
    /// Dialect (Java `dialect`).
    pub dialect: Option<Rc<dyn GraphTargetDialect>>,
    /// Source instruction (Java `src`, via constructor).
    pub src: Option<Rc<dyn GraphSourceItem>>,
    /// Line start instruction (Java `lineStartItem`).
    pub line_start_item: Option<Rc<dyn GraphSourceItem>>,
    /// Precedence (Java `precedence`).
    pub precedence: i32,
    /// Wrapped value (Java `value`; used e.g. by `PushItem`).
    /// `Rc`-shared like the Java reference: `DupIns`
    /// temp wrappers (`SetTemporaryItem`/`DuplicateSourceItem`/
    /// `DuplicateItem`) all hold the *same* Java object; sharing
    /// here keeps `dup <binop>` chains linear instead of
    /// deep-cloning the subtree per level. Mutations go through
    /// [`Self::value_mut`] (copy-on-write).
    pub value: Option<Rc<dyn GraphTargetItem>>,
    /// Recorded IR counterpart. Item clones
    /// share this immutable expression through its `Rc`.
    pub recorded_ir: Option<ExprRef>,
    /// Additional source positions (Java `moreSrc`, lazily created
    /// by `getMoreSrc()`; empty here until added).
    pub more_src: Vec<GraphSourceItemPos>,
    /// First graph part (Java `firstPart`).
    pub first_part: Option<GraphPartRef>,
    /// Position (Java `pos`).
    pub pos: i32,
    /// Output position, -1 when unset (Java `outputPos`).
    pub output_pos: i32,
    /// Line (Java `line`).
    pub line: i32,
    /// Comment (Java `comment`).
    pub comment: String,
    /// Highlight source data (Java `srcData`, lazily
    /// created by `getSrcData()`; interior-mutable
    /// because printing mutates it through `&self`,
    /// and `Rc`-shared because the writer's offset
    /// frames hold the same cell Java passes by
    /// reference — mutations during `appendTo` are
    /// visible to spans recorded later in the print).
    pub src_data: Rc<RefCell<Option<HighlightData>>>,
}

thread_local! {
    /// Cloned items on this thread (print
    /// budget): every item clone passes through
    /// `TargetBase::clone`, so this counts cloned nodes
    /// across all deep clones.
    static CLONED_ITEMS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Reachability-walk steps on this thread (
    /// print budget): `hasPathTo`/`getReachableParts`
    /// add one unit per part visited.
    static PATH_STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Cloned items on this thread (see `CLONED_ITEMS`).
#[must_use]
pub(crate) fn cloned_items() -> u64 {
    CLONED_ITEMS.with(std::cell::Cell::get)
}

/// Reachability steps on this thread (see `PATH_STEPS`).
#[must_use]
pub(crate) fn path_steps() -> u64 {
    PATH_STEPS.with(std::cell::Cell::get)
}

/// Adds reachability steps on this thread.
pub(crate) fn add_path_steps(n: u64) {
    PATH_STEPS.with(|c| c.set(c.get() + n));
}

/// Resets both work counters on this thread.
pub(crate) fn reset_work_counters() {
    CLONED_ITEMS.with(|c| c.set(0));
    PATH_STEPS.with(|c| c.set(0));
}

thread_local! {
    /// Active `printGraph` nesting depth on this thread
    /// (0 = outside print; counters only meaningful inside).
    pub(crate) static PRINT_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Per-body work budgets for `printGraph`:
/// Java aliases items (O(1) per level); the owned-box
/// port deep-clones subtrees and re-walks reachability
/// per branch (measured: 413M clones on a corpus body
/// vs a legit max of ~250k). Exceeding either budget
/// raises the same typed failure as the Java depth
/// guard (`Graph.java:4748`) instead of grinding past
/// the corpus timeout.
const PRINT_CLONE_BUDGET: u64 = 2_000_000;
/// raised from 5M when closure builds started
/// charging their bitset words (units changed). Calibration
/// under the word-charging accounting: legit large bodies
/// complete at ~5.6M charged steps in ~3s (Whol137 bodies
/// 398/1064, corpus run idx 158); pathological bodies run
/// to ~40M/17s (Strange-District body 0, run idx 1870) and
/// abort typed at this bound in ~10s instead of grinding
/// to completion. 12M keeps ~2x headroom over the legit
/// calibration point.
///
/// The limit scales with graph size: legit reachability
/// work (closure builds per branch context, cross-product
/// common-part queries) grows with part count — measured
/// complete bodies run up to ~9.4k charged steps per part
/// (largest graphs included) — while blowup bodies run
/// orders of magnitude beyond their part count. The
/// allowance is `parts * PRINT_PATH_BUDGET_PER_PART`
/// clamped to `[PRINT_PATH_BUDGET_MIN, PRINT_PATH_BUDGET_MAX]`;
/// small bodies keep the original bound, and the clone
/// budget above is unchanged (representation blowups trip
/// there regardless of graph size).
const PRINT_PATH_BUDGET_MIN: u64 = 12_000_000;
const PRINT_PATH_BUDGET_PER_PART: u64 = 16_384;
const PRINT_PATH_BUDGET_MAX: u64 = 256_000_000;

thread_local! {
    /// Active per-print path budget (set at `printGraph`
    /// entry from the graph's part count; see above).
    pub(crate) static PATH_BUDGET_LIMIT: std::cell::Cell<u64> =
        const { std::cell::Cell::new(PRINT_PATH_BUDGET_MIN) };
}

/// Per-translate-session budget guard: a nested print
/// (a `newfunction` body rendered inside an outer
/// print) budgets against its own graph size.
/// Session entry saves the outer counters/limit and
/// resets them; drop restores them untouched (inner
/// spend is not charged to the outer session, whose
/// allowance scales with the outer graph only — the
/// 60s corpus cap remains the bound on pathological
/// render counts). Top-level entries (depth 0) are
/// handled by the `print_graph_inner` entry reset.
pub(crate) struct BudgetSessionGuard {
    saved: Option<(u64, u64, u64)>,
}

impl BudgetSessionGuard {
    /// Enters a nested session over `parts` graph parts.
    #[must_use]
    pub(crate) fn enter(parts: usize) -> Self {
        if PRINT_DEPTH.with(std::cell::Cell::get) == 0 {
            return Self { saved: None };
        }
        let saved = (
            cloned_items(),
            path_steps(),
            PATH_BUDGET_LIMIT.with(std::cell::Cell::get),
        );
        reset_work_counters();
        set_path_budget_limit(parts);
        Self { saved: Some(saved) }
    }
}

impl Drop for BudgetSessionGuard {
    fn drop(&mut self) {
        if let Some((cloned, paths, limit)) = self.saved {
            CLONED_ITEMS.with(|c| c.set(cloned));
            PATH_STEPS.with(|c| c.set(paths));
            PATH_BUDGET_LIMIT.with(|c| c.set(limit));
        }
    }
}

/// Sets the active path budget for a top-level print over
/// `parts` graph parts (see `PRINT_PATH_BUDGET_PER_PART`).
pub(crate) fn set_path_budget_limit(parts: usize) {
    let scaled = (parts as u64)
        .saturating_mul(PRINT_PATH_BUDGET_PER_PART)
        .clamp(PRINT_PATH_BUDGET_MIN, PRINT_PATH_BUDGET_MAX);
    PATH_BUDGET_LIMIT.with(|limit| limit.set(scaled));
}

/// Raises the typed budget failure once either per-body
/// work budget is spent (checked at the `printGraph` loop
/// top and inside the reachability walks, whose single
/// call can otherwise burn seconds between loop tops —
///). No-op outside an active print.
pub(crate) fn check_print_budget() {
    if PRINT_DEPTH.with(std::cell::Cell::get) == 0 {
        return;
    }
    assert!(
        cloned_items() <= PRINT_CLONE_BUDGET
            && path_steps() <= PATH_BUDGET_LIMIT.with(std::cell::Cell::get),
        "printGraph work budget exceeded."
    );
}

impl Clone for TargetBase {
    /// Java `clone()` shares sub-objects; the wrapped value is
    /// `Rc`-shared the same way, other fields are
    /// shared/cloned shallowly like Java references.
    fn clone(&self) -> Self {
        let over = CLONED_ITEMS.with(|c| {
            let v = c.get() + 1;
            c.set(v);
            v > PRINT_CLONE_BUDGET
        });
        if over {
            // A single deep-clone burst (one `clone_box`
            // recursion expanding shared subtrees) can
            // allocate gigabytes between loop-top budget
            // checks (measured: 524k -> 4.33M clones and
            // 1.9 GB -> 59.3 GB RSS between two checks).
            // Trip the typed budget failure at the crossing
            // itself so the partial clone unwinds and frees
            // instead of grinding on; bodies that complete
            // under the budget today are unaffected (the
            // counter only rises within a session).
            check_print_budget();
        }
        Self {
            dialect: self.dialect.clone(),
            src: self.src.clone(),
            line_start_item: self.line_start_item.clone(),
            precedence: self.precedence,
            value: self.value.clone(),
            recorded_ir: self.recorded_ir.clone(),
            more_src: self
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos))
                .collect(),
            first_part: self.first_part.clone(),
            pos: self.pos,
            output_pos: self.output_pos,
            line: self.line,
            comment: self.comment.clone(),
            src_data: self.src_data.clone(),
        }
    }
}

impl TargetBase {
    /// Clone with the wrapped value dropped (Java constructor
    /// field copies share the wrapped item itself, never a
    /// copy of its subtree;). Deliberately not charged to
    /// the clone budget: this is the O(1) Java-constructor
    /// copy (`PushItem` wraps on every `finishBlock`), not a
    /// deep subtree clone — the budget guards representation
    /// blowup via [`Clone`] node counts.
    #[must_use]
    pub fn clone_without_value(&self) -> Self {
        Self {
            dialect: self.dialect.clone(),
            src: self.src.clone(),
            line_start_item: self.line_start_item.clone(),
            precedence: self.precedence,
            value: None,
            recorded_ir: None,
            more_src: self
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos))
                .collect(),
            first_part: self.first_part.clone(),
            pos: self.pos,
            output_pos: self.output_pos,
            line: self.line,
            comment: self.comment.clone(),
            src_data: self.src_data.clone(),
        }
    }
}

impl Default for TargetBase {
    fn default() -> Self {
        Self::new(None, None, None, NOPRECEDENCE, None)
    }
}

impl TargetBase {
    /// Constructs the base state (Java constructors).
    #[must_use]
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
        precedence: i32,
        value: Option<Rc<dyn GraphTargetItem>>,
    ) -> Self {
        Self {
            dialect,
            src,
            line_start_item,
            precedence,
            value,
            recorded_ir: None,
            more_src: Vec::new(),
            first_part: None,
            pos: 0,
            output_pos: -1,
            line: 0,
            comment: String::new(),
            src_data: Rc::new(RefCell::new(None)),
        }
    }

    /// Mutable access to the wrapped value (Java field mutation
    /// through the shared reference). Copy-on-write: when the
    /// value is shared (e.g. the three `DupIns` temp wrappers over
    /// one `Rc`, mirroring Java's single shared object), this
    /// holder first receives a private clone so other holders are
    /// unaffected.
    pub fn value_mut(&mut self) -> Option<&mut (dyn GraphTargetItem + 'static)> {
        let value = self.value.as_mut()?;
        if Rc::get_mut(value).is_none() {
            *value = Rc::from(value.clone_box());
        }
        Rc::get_mut(value)
    }

    /// Mutable highlight data, created on first use
    /// (Java `getSrcData()`, GraphTargetItem.java:326-332).
    #[must_use]
    pub fn src_data_mut(&self) -> RefMut<'_, HighlightData> {
        RefMut::map(self.src_data.borrow_mut(), |slot| {
            slot.get_or_insert_with(HighlightData::default)
        })
    }

    /// Snapshot of the highlight data, if created
    /// (Java field read; no port consumer besides tests).
    #[must_use]
    pub fn src_data_snapshot(&self) -> Option<HighlightData> {
        self.src_data.borrow().clone()
    }

    /// Base with `NOPRECEDENCE` and no value (common Java
    /// `super(null, null, null, NOPRECEDENCE)` shape).
    #[must_use]
    pub fn noprec(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<Rc<dyn GraphSourceItem>>,
        line_start_item: Option<Rc<dyn GraphSourceItem>>,
    ) -> Self {
        Self::new(dialect, src, line_start_item, NOPRECEDENCE, None)
    }
}

impl std::fmt::Debug for TargetBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TargetBase")
            .field("precedence", &self.precedence)
            .field("pos", &self.pos)
            .field("output_pos", &self.output_pos)
            .field("line", &self.line)
            .field("comment", &self.comment)
            .field("has_dialect", &self.dialect.is_some())
            .field("has_src", &self.src.is_some())
            .field("has_value", &self.value.is_some())
            .finish_non_exhaustive()
    }
}

/// Borrowed view of `getNotCoercedNoDup` for read-only
/// inspections: Java returns `this`/the wrapped
/// value by reference, while the owned form deep-clones
/// container subtrees per call. Mirrors the owned
/// overrides: only `PushItem` unwraps (to its value,
/// recursively); the remaining overriders return `this`.
/// Free function over `&dyn` because trait defaults
/// cannot unsized-cast `self` (see `as_any_mut` note).
#[must_use]
pub fn not_coerced_no_dup_ref(item: &dyn GraphTargetItem) -> &dyn GraphTargetItem {
    use crate::graph::model::push_item::PushItem;
    if let Some(push) = item.as_any().downcast_ref::<PushItem>()
        && let Some(value) = push.value()
    {
        return not_coerced_no_dup_ref(value);
    }
    item
}
