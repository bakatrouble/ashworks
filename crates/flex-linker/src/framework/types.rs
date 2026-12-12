//! Framework linkage shared types: closure inputs, outputs, and traversal state.
//!
//! Split from `framework.rs`; see [`crate::framework`] for the Java map.

use std::collections::{HashSet, VecDeque};

use flex_swc::{Linkage, SwcContext};

/// Synthetic version-stamp unit source name (emitted by the pre-link
/// `post_run`; mirrors the generated `_version`/mixin units).
pub const VERSION_STAMP_SOURCE: &str = "_framework_version";
/// Definition carried by the version-stamp unit.
pub const VERSION_STAMP_DEF: &str = "_FrameworkVersion";

/// `true` when a link unit is the synthetic version stamp. The reference
/// folds version stamping into the movie metadata path (`ProductInfo` /
/// `Metadata`), never into a real `DoABC2` — the linker skips these units.
#[must_use]
pub fn is_version_stamp(source_name: &str, definitions: &[String]) -> bool {
    source_name == VERSION_STAMP_SOURCE || definitions.iter().any(|d| d == VERSION_STAMP_DEF)
}

/// One framework script pulled into the link: the winning definition's
/// catalog script plus its real `library.swf` ABC bytes.
#[derive(Debug, Clone)]
pub struct FrameworkScript {
    /// Catalog `<script name>` (slash form, e.g. `mx/controls/Button`);
    /// emitted as the `DoABC2` name (pre-merge fidelity — PostLink later
    /// merges per-frame blobs into `frameN`, which is still a gap).
    pub script_name: String,
    /// SWC location owning the winning script.
    pub swc_location: String,
    /// Linkage of the winning assignment (always linkable here).
    pub linkage: Linkage,
    /// All defs of the winning script.
    pub defs: Vec<String>,
    /// Catalog dependency defs of the winning script (inheritance
    /// prerequisites, plain deps, and resource-bundle ids for the
    /// configured locales) — the edges frame claiming walks.
    pub deps: Vec<String>,
    /// Catalog inheritance prerequisites (`type="i"` deps, catalog
    /// order) — the `DependencyWalker` prerequisite edges for frame
    /// emission order. Subset of `deps` (which lists them first).
    pub pres: Vec<String>,
    /// Plain deps in `CULinkable` insertion order (expressions,
    /// namespaces, types categories, each in its own `HashSet`
    /// iteration order, then resource-bundle ids): only the tiebreak
    /// for the deps bucket walk in frame emission order. Empty for
    /// hand-built scripts (callers fall back to `deps`).
    pub deps_insertion: Vec<String>,
    /// Real ABC bytecode from the SWC's `library.swf`.
    pub abc: Vec<u8>,
    /// Owning library's catalog `<keep-as3-metadata>` names
    /// (`SwcLibrary.getMetadata`): the FlexMovie PostLink keep-set
    /// unions these for every linked script's library.
    pub library_metadata: Vec<String>,
}

/// PostLink metadata keep set for a movie (mirrors
/// `PostLink.run(Movie)` + `FlexMovie.getMetadata`): the user's
/// `-compiler.keep-as3-metadata` names unioned with the catalog
/// keep lists of every linked script's library. Scripts in the
/// closure are exactly the exported ones (extern/playerglobal
/// scripts never reach the closure, matching the reference's
/// `isSwcScriptOwner && !isInternal` gate).
#[must_use]
pub fn movie_keep_metadata(user: &[String], framework: &[FrameworkScript]) -> HashSet<String> {
    let mut keep: HashSet<String> = user.iter().cloned().collect();
    for script in framework {
        keep.extend(script.library_metadata.iter().cloned());
    }
    keep
}

/// Owning library's catalog keep list for one winning script
/// (`SwcLibrary.getMetadata`); empty when the SWC left the cache.
#[must_use]
pub fn library_keep_names(cache: &flex_swc::SwcCache, hit: &flex_swc::DefHit) -> Vec<String> {
    cache
        .get(&hit.swc_location)
        .and_then(|swc| swc.catalog.libraries.get(&hit.library_path))
        .map_or_else(Vec::new, |lib| lib.metadata.clone())
}

/// Dependency closure over the framework libpath.
#[derive(Debug, Default)]
pub struct FrameworkClosure {
    /// Reachable scripts in link order (prerequisites before dependants).
    pub scripts: Vec<FrameworkScript>,
    /// Referenced defs with extern linkage (type-check only, never linked).
    pub extern_refs: Vec<String>,
    /// Referenced defs found nowhere (caller diagnostics usually fail first).
    pub unresolved: Vec<String>,
}

/// Framework-closure failure.
#[derive(Debug, thiserror::Error)]
pub enum FrameworkError {
    /// A reachable script carries no ABC bytes in its `library.swf`.
    #[error("no ABC for script {script} (def {def})")]
    NoAbc { def: String, script: String },
    /// Prerequisite cycle among framework scripts.
    #[error("framework dependency cycle: {0}")]
    Cycle(String),
    /// `library.swf` index failure.
    #[error("library.swf index error: {0}")]
    Index(String),
}

/// One script's dependency edges in def terms, split like `CULinkable`:
/// `i` deps are prerequisites, everything else plain dependencies.
pub(crate) struct ScriptEdges {
    pub(crate) prereqs: Vec<String>,
    pub(crate) deps: Vec<String>,
    /// Plain deps in `CULinkable` insertion order (expressions,
    /// namespaces, types — each category in its own `HashSet` iteration
    /// order): the tiebreak for the final deps `HashSet` bucket walk in
    /// frame emission order.
    pub(crate) deps_insertion: Vec<String>,
}

/// One traversal step for a def name: linked script key, extern,
/// local, or missing.
pub(crate) enum Step {
    Script((String, String)),
    Extern(String),
    Local,
    Missing(String),
}

/// One DFS frame: visited script plus its pending prerequisite cursor.
pub(crate) struct Frame {
    pub(crate) key: (String, String),
    pub(crate) def: String,
}

/// One DFS stack entry: visited script plus its pending prerequisite cursor.
pub(crate) type DfsStack = Vec<(Frame, Vec<String>, usize)>;

/// De-duplicated traversal queue (the `queue` half of
/// `DependencyWalker.traverse`).
#[derive(Default)]
pub(crate) struct WorkQueue {
    queue: VecDeque<String>,
    queued: HashSet<String>,
}

impl WorkQueue {
    pub(crate) fn push(&mut self, name: String) {
        if self.queued.insert(name.clone()) {
            self.queue.push_back(name);
        }
    }

    pub(crate) fn pop_front(&mut self) -> Option<String> {
        self.queue.pop_front()
    }
}

/// One deferred dependency's disposition: queued, recorded, or skipped.
pub(crate) enum DrainAction {
    Push(String),
    Extern(String),
    Missing(String),
    Skip,
}

pub(crate) fn script_edges(ctx: &SwcContext, def: &str) -> Option<ScriptEdges> {
    let hit = ctx.lookup_def(def)?;
    let mut prereqs = Vec::new();
    let mut deps = Vec::new();
    // Plain deps grouped by catalog category (`e` expressions, `n`
    // namespaces, `s` signature/types, anything else last) in catalog
    // order, for the `CULinkable` insertion-order reconstruction below.
    let mut grouped: [Vec<String>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let group_of = |ty: Option<&str>| match ty {
        Some("e") => 0,
        Some("n") => 1,
        Some("s") => 2,
        _ => 3,
    };
    for (id, ty) in &hit.deps {
        if ty.as_deref() == Some("i") {
            if !prereqs.contains(id) {
                prereqs.push(id.clone());
            }
        } else {
            if !deps.contains(id) {
                deps.push(id.clone());
            }
            // Per-category membership (an id listed under both `s` and
            // `e` lives in both ASC sets; `CULinkable` inserts it via
            // the expressions set first) — dedup only within a category.
            let group = &mut grouped[group_of(ty.as_deref())];
            if !group.contains(id) {
                group.push(id.clone());
            }
        }
    }
    // `CULinkable` builds its deps `HashSet` by inserting the
    // expressions set, then namespaces, then types (each an ASC
    // `HashSet<Name>` iterated in bucket order) — the within-bucket
    // tiebreak of the final deps iteration is that insertion sequence,
    // not catalog order (verified against the reference link report:
    // `mx.managers:SystemManager` deps reproduce exactly).
    let mut deps_insertion: Vec<String> = Vec::with_capacity(deps.len());
    for group in grouped {
        let n = group.len();
        deps_insertion.extend(crate::link_report::hashset_order_qname(group, n));
    }
    Some(ScriptEdges {
        prereqs,
        deps,
        deps_insertion,
    })
}
