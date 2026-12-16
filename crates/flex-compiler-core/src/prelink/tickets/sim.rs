//! Java `batch2` ticket simulation core: stage execution, minting
//! file-private tickets at `analyze1` (the `FlowAnalyzer`
//! Inheritance branch, `Context.statics.ticket_count++`, reset by
//! `ContextStatics.reuse()` after every batch segment).
//! Readiness/wave picking lives in `super::check`; graph
//! construction and segment driving in `super::graph`/`super`.

use std::collections::HashSet;
use std::sync::Arc;

use crate::GeneratedKind;

/// Node categories: application units split by suffix, SWC wrapper
/// units, and playerglobal units (internal: never reset by `reuse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NodeKind {
    As,
    Css,
    Props,
    Swc,
    Player,
}

/// One resolved dependency edge: a graph node, a pre-completed
/// playerglobal builtin (gates pass, never appended), a watcher
/// companion (a real unit in Java's table, appended only by the
/// host generate hook), or unresolved (no source anywhere).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dep {
    Unresolved,
    Player,
    Watcher,
    Node(usize),
}

impl Dep {
    pub(super) fn node(self) -> Option<usize> {
        match self {
            Dep::Node(index) => Some(index),
            Dep::Unresolved | Dep::Player | Dep::Watcher => None,
        }
    }
}

/// One simulation node (application unit, SWC script wrapper,
/// playerglobal script, or a binding pseudo-unit).
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "simulation node flags mirror the reference phase state"
)]
pub struct TicketNode {
    pub(super) name: std::sync::Arc<str>,
    pub(super) kind: NodeKind,
    /// Creation-site role copied from the unit's `Source`
    /// (`GeneratedKind`), used to place the node in the Java PreLink /
    /// postRun / CSS-embed append segments. Never derived from `name`:
    /// Java stamps the identity when it constructs each generated
    /// `Source` (`StylesContainer.java:693-696`, `PreLink.java:
    /// 1064-1074,1236-1244,2655-2665`, `EmbedEvaluator.java:430-437`).
    pub(super) generated_kind: GeneratedKind,
    pub(super) defs: Arc<[String]>,
    /// Dependency edges per category slot (`i`/`n`/`s`/`e`).
    /// Wired edges per slot; `Arc` shares immutable catalog templates.
    pub deps: std::sync::Arc<[Vec<Dep>; 4]>,
    /// Raw `(name, kind-codes)` edges as recorded, for the generated
    /// companion hooks (watcher matching, deferred seeds).
    pub(super) raw_deps: Arc<[(String, String)]>,
    pub stage: u8,
    pub typeinfo: bool,
    /// Cached-typeInfo flag (`CompilationUnit.hasTypeInfo`): true for
    /// SWC/playerglobal units copied from the library cache
    /// (`Source.copyCompilationUnit`, Source.java:823-829) and for any
    /// unit that reached `Done` (`setState(Done)`,
    /// CompilationUnit.java:463-467); false for application units and
    /// for library units first compiled in a later batch iteration
    /// (their `unitsReset` cleared it via `removeTypeInfo`,
    /// CompilationUnit.java:379-397). Gates `analyze1` minting.
    pub cached_typeinfo: bool,
    pub(super) appended: bool,
    pub check_mask: u64,
    pub deep_mask: u64,
    pub ticket: Option<u32>,
    pub internal: bool,
    pub(super) size: u32,
}

impl TicketNode {
    /// Watcher companion identity from the generation event
    /// (`GeneratedKind::WatcherSetup` on the source unit;
    /// `DataBindingExtension.java:153-160` generates the companion
    /// at host generate time): dependency appends skip these nodes
    /// and the host `generate` hook appends them instead.
    pub(super) fn is_watcher(&self) -> bool {
        self.generated_kind == GeneratedKind::WatcherSetup
    }

    pub(super) fn new(
        name: String,
        kind: NodeKind,
        generated_kind: GeneratedKind,
        defs: Vec<String>,
        raw_deps: Vec<(String, String)>,
        internal: bool,
        size: u32,
    ) -> Self {
        Self {
            name: name.into(),
            kind,
            generated_kind,
            defs: defs.into(),
            deps: std::sync::Arc::new(Default::default()),
            raw_deps: raw_deps.into(),
            stage: 0,
            typeinfo: false,
            cached_typeinfo: matches!(kind, NodeKind::Swc | NodeKind::Player),
            appended: false,
            check_mask: 0,
            deep_mask: 0,
            ticket: None,
            internal,
            size,
        }
    }
}

/// Completed-stage indices (`CompilerAPI` workflow bits with the
/// preprocess step counted, as in the validated offline simulation).
pub(super) const P1: u8 = 2;
pub(super) const P2: u8 = 3;
pub(super) const A1: u8 = 4;
pub(super) const A2: u8 = 5;
pub(super) const A3: u8 = 6;
pub(super) const A4: u8 = 7;
pub(super) const GEN: u8 = 8;
pub(super) const POST: u8 = 9;

/// Case-insensitive source-extension check (`Main.mxml`, theme
/// `spark.css` paths): the mime dispatch key, mirroring
/// `mime_for_path`'s lowercased extension compare.
pub(super) fn has_ext(name: &str, ext: &str) -> bool {
    std::path::Path::new(name)
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(ext))
}

pub(super) fn slot(cat: u8) -> usize {
    match cat {
        b'i' => 0,
        b'n' => 1,
        b's' => 2,
        _ => 3,
    }
}

pub(super) fn bit(slot: usize, stage: u8) -> u64 {
    1_u64 << (slot * 16 + usize::from(stage))
}

/// Resumable batch2 simulation with ticket minting. Generated
/// companion hooks mirror the reference append sites: binding
/// pseudo-units at host `parse2`, the watcher companion at host
/// `generate` (second iteration only), embed classes at CSS
/// `generate`, resource bundles at the root's `analyze2`.
#[derive(Debug)]
pub struct TicketSim {
    pub nodes: Vec<TicketNode>,
    pub sources: Vec<usize>,
    pub counter: u32,
    pub phase: u8,
    pub(super) deferred: HashSet<usize>,
    pub(super) hosts_with_watcher: Vec<usize>,
    pub watcher_nodes: Vec<usize>,
    /// CSS embed-carrier nodes (creation-site `GeneratedKind::CssEmbedAsset`).
    pub embed_nodes: Vec<usize>,
    pub(super) bundle_nodes: Vec<usize>,
    pub(super) pseudo_nodes: Vec<usize>,
    pub(super) closure_defs: HashSet<String>,
    /// `CompilerConfiguration.factor()` (`:1312-1317`, default 1000):
    /// divisor in `calculateBudget` (`CompilerAPI.java:1050-1062`),
    /// threaded from the driver's `CompileConfig.factor`.
    pub factor: f64,
}

impl TicketSim {
    pub fn append(&mut self, node: usize) -> bool {
        if node >= self.nodes.len() || self.nodes[node].appended {
            return false;
        }
        self.nodes[node].appended = true;
        self.sources.push(node);
        true
    }

    fn resolve_deps(&mut self, node: usize, cats: &[u8]) {
        for &cat in cats {
            for dep in self.nodes[node].deps[slot(cat)].clone() {
                let Some(target) = dep.node() else { continue };
                if self.nodes[target].is_watcher() {
                    continue;
                }
                if self.phase == 1 && self.deferred.contains(&target) {
                    continue;
                }
                self.append(target);
            }
        }
    }

    fn on_generate(&mut self, node: usize) {
        // First B1 iteration: the host's generate fails on the
        // watcher circularity, so no companion appends happen yet.
        if self.phase == 1 {
            return;
        }
        let raw_names: Vec<String> = self.nodes[node]
            .raw_deps
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        for watcher in self.watcher_nodes.clone() {
            if self.nodes[watcher].appended {
                continue;
            }
            let Some(def) = self.nodes[watcher].defs.first().cloned() else {
                continue;
            };
            if raw_names.iter().any(|name| name == &def) {
                self.append(watcher);
            }
        }
        if self.nodes[node].kind == NodeKind::Css {
            for embed in self.embed_nodes.clone() {
                self.append(embed);
            }
        }
    }

    fn execute(&mut self, node: usize) {
        if self.nodes[node].stage >= POST {
            return;
        }
        self.nodes[node].stage += 1;
        let stage = self.nodes[node].stage;
        let library = matches!(self.nodes[node].kind, NodeKind::Swc | NodeKind::Player);
        if (library && stage >= P1) || (!library && stage >= P2) {
            self.nodes[node].typeinfo = true;
        }
        match stage {
            P1 => self.resolve_deps(node, b"i"),
            P2 => {
                if has_ext(&self.nodes[node].name, "mxml") {
                    for pseudo in self.pseudo_nodes.clone() {
                        self.append(pseudo);
                    }
                }
            }
            A1 => {
                // The FlowAnalyzer file-private mint
                // (`FlowAnalyzer.java:2652` via `Context.java:190-203`)
                // fires at `analyze1` only when the unit has no cached
                // typeInfo: `As3Compiler.analyze1` returns at once when
                // `unit.hasTypeInfo` (As3Compiler.java:507-510), and
                // `AbcCompiler.analyze1` likewise (AbcCompiler.java:
                // 288-296). Library units copied from the SWC cache
                // therefore never mint, but library units first
                // compiled in a later batch iteration (the deferred
                // set, typeInfo cleared by `unitsReset`) mint here and
                // consume counter values in that iteration.
                if !self.nodes[node].cached_typeinfo && self.nodes[node].ticket.is_none() {
                    self.nodes[node].ticket = Some(self.counter);
                    self.counter += 1;
                }
                self.resolve_deps(node, b"n");
            }
            A2 => {
                self.resolve_deps(node, b"s");
                self.resolve_deps(node, b"e");
                if has_ext(&self.nodes[node].name, "mxml") {
                    for bundle in self.bundle_nodes.clone() {
                        let first = self.nodes[bundle].defs.first().cloned();
                        if first.is_some_and(|def| self.closure_defs.contains(&def)) {
                            self.append(bundle);
                        }
                    }
                }
            }
            GEN => {
                self.on_generate(node);
                // `markDone` sets `Done` when bytecode is available
                // (CompilerAPI.java:4415-4419), and `setState(Done)`
                // sets `hasTypeInfo = typeInfo != null`
                // (CompilationUnit.java:463-467). The first-iteration
                // host generate fails on the watcher circularity and
                // produces no bytecode, so it never reaches `Done`.
                if !(self.phase == 1 && self.hosts_with_watcher.contains(&node)) {
                    self.nodes[node].cached_typeinfo = true;
                }
                self.resolve_deps(node, b"e");
            }
            POST => self.resolve_deps(node, b"e"),
            _ => {}
        }
    }

    /// One `batch2` segment: waves to fixpoint.
    pub fn batch2(&mut self) {
        let mut waves = 0_usize;
        while let Some(targets) = self.next_source() {
            waves += 1;
            if waves > 10_000 {
                break;
            }
            if targets
                .iter()
                .all(|&node| node.is_none_or(|n| self.nodes[n].stage >= POST))
            {
                break;
            }
            let mut post = 0_usize;
            for node in targets.iter().copied().flatten() {
                let st = self.nodes[node].stage;
                if (GEN..POST).contains(&st) {
                    post += 1;
                }
                if st < POST {
                    self.execute(node);
                }
            }
            if post == targets.len() && self.sources.len() == targets.len() {
                break;
            }
        }
    }

    /// `reuse()` + `unitsReset` between B1 iterations
    /// (`CompilerAPI.java:1298,1758-1777`): the shared ticket counter
    /// resets, every non-internal unit that has not generated yet
    /// (no bytecode, `Source.isCompiled` Source.java:301-304) is
    /// reset — workflow, typeInfo and ticket cleared
    /// (`CompilationUnit.reset`, CompilationUnit.java:379-397) — and
    /// generated units keep their state with check bits cleared.
    /// Internal (playerglobal) units are untouched. The first host
    /// generate fails on the watcher circularity, so the host is
    /// among the reset units here.
    pub fn units_reset(&mut self) {
        self.counter = 0;
        for &node in &self.sources.clone() {
            if self.nodes[node].internal {
                continue;
            }
            self.nodes[node].check_mask = 0;
            self.nodes[node].deep_mask = 0;
            // Hosts with a watcher companion are never compiled by
            // the first generate (it fails on the circularity), even
            // when the simulated host reached the generate stage.
            if self.nodes[node].stage < GEN || self.hosts_with_watcher.contains(&node) {
                self.nodes[node].stage = 0;
                self.nodes[node].typeinfo = false;
                self.nodes[node].cached_typeinfo = false;
                self.nodes[node].ticket = None;
            }
        }
    }

    /// `batch`: `batch2` + `reuse` (counter reset), resetting
    /// not-yet-generated units while any remain.
    pub(super) fn batch(&mut self) {
        let mut iteration = 0_usize;
        loop {
            iteration += 1;
            self.batch2();
            self.counter = 0;
            let mut reset = 0_usize;
            for &node in &self.sources.clone() {
                if !self.nodes[node].internal {
                    self.nodes[node].check_mask = 0;
                    self.nodes[node].deep_mask = 0;
                    if self.nodes[node].stage < GEN {
                        reset += 1;
                    }
                }
            }
            if reset == 0 {
                break;
            }
            for &node in &self.sources.clone() {
                if !self.nodes[node].internal && self.nodes[node].stage < GEN {
                    self.nodes[node].stage = 0;
                    self.nodes[node].typeinfo = false;
                    self.nodes[node].cached_typeinfo = false;
                    self.nodes[node].ticket = None;
                }
            }
            if iteration > 20 {
                break;
            }
        }
    }
}
