//! Compilation units and their attribute/symbol tables.

use std::collections::HashMap;

use crate::{Source, Stage};

/// Bitflag workflow marker per compilation unit, mirroring
/// `CompilationUnit.workflow` (`preprocess`, `parse1`, … `generate` bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Workflow(u32);

impl Workflow {
    const PREPROCESS: u32 = 1 << 0;
    const PARSE1: u32 = 1 << 1;
    const PARSE2: u32 = 1 << 2;
    const ANALYZE1: u32 = 1 << 3;
    const ANALYZE2: u32 = 1 << 4;
    const ANALYZE3: u32 = 1 << 5;
    const ANALYZE4: u32 = 1 << 6;
    const GENERATE: u32 = 1 << 7;
    const POSTPROCESS: u32 = 1 << 8;
    const DONE: u32 = 1 << 9;

    fn bit(stage: Stage) -> u32 {
        // Driver-side resolve steps ride on the preceding sub-compiler
        // stage's bit; they leave no separate mark in Java either.
        match stage {
            Stage::Preprocess => Self::PREPROCESS,
            Stage::Parse1 | Stage::ResolveInheritance => Self::PARSE1,
            Stage::Parse2 => Self::PARSE2,
            Stage::Analyze1 | Stage::ResolveNamespace => Self::ANALYZE1,
            Stage::Analyze2 | Stage::ResolveType | Stage::ResolveExpression => Self::ANALYZE2,
            Stage::Analyze3 => Self::ANALYZE3,
            Stage::Analyze4 => Self::ANALYZE4,
            Stage::Generate => Self::GENERATE,
            Stage::Postprocess => Self::POSTPROCESS,
        }
    }

    /// Ordered sub-compiler stages of one full pass.
    pub const ORDER: [Stage; 9] = [
        Stage::Preprocess,
        Stage::Parse1,
        Stage::Parse2,
        Stage::Analyze1,
        Stage::Analyze2,
        Stage::Analyze3,
        Stage::Analyze4,
        Stage::Generate,
        Stage::Postprocess,
    ];

    #[must_use]
    pub fn has(&self, stage: Stage) -> bool {
        self.0 & Self::bit(stage) != 0
    }

    pub fn set(&mut self, stage: Stage) {
        self.0 |= Self::bit(stage);
    }

    #[must_use]
    pub fn is_done(&self) -> bool {
        self.0 & Self::DONE != 0
    }

    pub fn mark_done(&mut self) {
        self.0 |= Self::DONE;
    }

    /// Next unfinished sub-compiler stage, if any.
    #[must_use]
    pub fn next_pending(&self) -> Option<Stage> {
        Self::ORDER.iter().copied().find(|s| !self.has(*s))
    }
}

/// Per-unit compiler state. Mirrors `flex2.compiler.CompilationUnit`:
/// one `Source` + syntax tree placeholder + [`CompilerContext`] +
/// workflow bits + codegen bytes placeholder.
#[derive(Debug)]
pub struct CompilationUnit {
    pub source_name: String,
    pub workflow: Workflow,
    pub context: CompilerContext,
    /// Real ABC image bytes (a complete `minor 16 / major 46` file produced
    /// by the [`abc`] emitter via [`crate::abc_emit`]). `None` until
    /// `generate` runs.
    pub bytes: Option<Vec<u8>>,
    /// Declared top-level definitions (QNames) — feeds the inheritance graph.
    pub definitions: Vec<String>,
    /// Package classes/interfaces this unit defines as `(package, short)`
    /// (forward-reference census; see [`Self::placeholders`]).
    pub defined_classes: Vec<(String, String)>,
    /// Identifier-like names this unit references (forward-reference
    /// census; metadata strings are not included).
    pub referenced_names: std::collections::HashSet<String>,
    /// Non-main unit classes some other unit references: the reference
    /// joint compile leaves them as placeholder package slots (script slot
    /// `0`, runtime self-lookup), filled by the driver before `generate`.
    pub placeholders: Vec<String>,
    /// Set by the driver at `generate` time when this unit is the first
    /// interface-defining unit that an earlier-generated unit depends
    /// on via an inheritance (`i`) or signature (`s`) edge (its
    /// script-init interface dance takes the `getscopeobject` publish
    /// shape in the reference backend). At most one unit per compile.
    pub interface_first_dep: bool,
    /// Classes this unit defines, censused at parse time (dynamic flag,
    /// printed base, member names) for the driver's cross-unit class
    /// table (see [`Self::external_classes`]).
    pub class_census: Vec<abc::emitter::ClassCensus>,
    /// Same-compilation classes from other units (dynamic flags, member
    /// names, bases), filled by the driver before `generate` and handed
    /// to the emitter so dynamic-receiver resolution matches the
    /// reference joint compile.
    pub external_classes: abc::emitter::ExternalClasses,
    /// QName dependencies discovered by resolve steps.
    pub dependencies: Vec<String>,
    /// Catalog category codes per entry of [`Self::dependencies`]
    /// (parallel; a set string over `i`/`n`/`s`/`e`, `""` when
    /// unclassified) — the `CompilationUnit` dependency sets
    /// (`inheritance`/`namespaces`/`types`/`expressions`) `CULinkable`
    /// feeds its deps `HashSet` from in category order. A name in
    /// several categories carries every code (Java's sets are
    /// independent).
    pub dependency_kinds: Vec<String>,
    /// Generated ActionScript text (MXML/CSS emitters, ASC lowering render).
    /// Diagnostic copy only — link input is [`CompilationUnit::bytes`].
    pub generated_text: Option<String>,
    /// Non-fatal diagnostics collected by sub-compiler passes.
    pub diagnostics: Vec<String>,
    /// Mixin classes announced by `[Mixin]` metadata or style sources
    /// (mirrors `CompilationUnit.mixins`, consulted by the loader
    /// `info()` mixin list).
    pub mixins: Vec<String>,
    /// Frame classes the unit announces through `[Frame(extraClass)]` and
    /// `[Frame(factoryClass)]` metadata (mirrors `CompilationUnit.extraClasses`):
    /// link roots of the frame export.
    pub extra_classes: Vec<String>,
    /// Resource bundle names from `[ResourceBundle("…")]` metadata
    /// (mirrors `CompilationUnit.resourceBundleHistory`).
    pub resource_bundle_history: Vec<String>,
    /// Movie assets this unit registers (mirrors `CompilationUnit.getAssets()`
    /// as the FXG transcoder uses it): the component class bound to the
    /// payload the linker transcodes into a SWF symbol.
    pub assets: Vec<UnitAsset>,
    /// `[Embed]` assets the unit declares (flex-as3 `EmbedAsset`), in source
    /// order; the linker transcodes them into the movie.
    pub embeds: Vec<UnitEmbed>,
    /// Generated embed asset classes `(qualified name, source)` the driver
    /// compiles as extra units.
    pub embed_classes: Vec<(String, String)>,
    /// MXML component table for attribute validation: `(class qname,
    /// merged component view)` for every component tag in this document,
    /// built in `parse1` when SWC definitions are seeded. Empty keeps the
    /// unchecked lowering.
    pub mxml_components: Vec<(String, flex_mxml::r#gen::ComponentInfo)>,
    /// Definition names known at `parse1` (SWC seeds), for the component
    /// existence half of validation.
    pub mxml_known_defs: Vec<String>,
}

/// One `[Embed]` asset a unit declares: the synthetic class its variable is
/// bound to, and the ordered `[Embed]` args (`source` first, then `symbol`
/// when present, then the rest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitEmbed {
    pub class_name: String,
    pub args: Vec<(String, String)>,
}

/// One movie asset a unit contributes: the class name the symbol binds to
/// (`SymbolClass`), the MIME the linker routes on, and the raw source bytes.
#[derive(Debug, Clone)]
pub struct UnitAsset {
    pub class_name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
    /// Images the payload names (`BitmapFill` `@Embed` sources), read beside
    /// the asset's source file.
    pub images: Vec<UnitImage>,
}

/// One image a movie asset references: the key as written in the source
/// (`a.png` for `@Embed('a.png')`) and the raw file bytes.
#[derive(Debug, Clone)]
pub struct UnitImage {
    pub source: String,
    pub bytes: Vec<u8>,
}

impl CompilationUnit {
    pub(super) fn for_source(source: &Source) -> Self {
        CompilationUnit {
            source_name: source.name.clone(),
            workflow: Workflow::default(),
            context: CompilerContext::default(),
            bytes: None,
            definitions: Vec::new(),
            defined_classes: Vec::new(),
            referenced_names: std::collections::HashSet::new(),
            placeholders: Vec::new(),
            interface_first_dep: false,
            class_census: Vec::new(),
            external_classes: abc::emitter::ExternalClasses::default(),
            dependencies: Vec::new(),
            dependency_kinds: Vec::new(),
            generated_text: None,
            diagnostics: Vec::new(),
            mixins: Vec::new(),
            extra_classes: Vec::new(),
            resource_bundle_history: Vec::new(),
            assets: Vec::new(),
            embeds: Vec::new(),
            embed_classes: Vec::new(),
            mxml_components: Vec::new(),
            mxml_known_defs: Vec::new(),
        }
    }

    /// Record a definition once (mirrors `SymbolTable` duplicate tolerance).
    pub fn add_definition(&mut self, qname: String) {
        if !self.definitions.contains(&qname) {
            self.definitions.push(qname);
        }
    }

    /// Record a dependency once (mirrors `DependencyGraph` edge dedup).
    pub fn add_dependency(&mut self, qname: String) {
        self.add_dependency_kinded(qname, "");
    }

    /// Record a dependency with its catalog category code (`i`/`n`/`s`/`e`)
    /// once. Java keeps independent per-category sets, so a name used
    /// in several categories accumulates every code (stored as a
    /// multi-char set string, e.g. `"es"`); an unclassified (`""`) entry
    /// gains codes from later classified adds.
    pub fn add_dependency_kinded(&mut self, qname: String, kind: &str) {
        if let Some(index) = self.dependencies.iter().position(|dep| dep == &qname) {
            let stored = &mut self.dependency_kinds[index];
            for ch in kind.chars() {
                if !stored.contains(ch) {
                    stored.push(ch);
                }
            }
            return;
        }
        self.dependencies.push(qname);
        self.dependency_kinds.push(kind.to_string());
    }

    /// Retain dependencies matching `keep`, dropping their kinds in
    /// sync (parallel to [`Self::dependencies`]).
    pub fn retain_dependencies(&mut self, mut keep: impl FnMut(&str) -> bool) {
        let mut deps: Vec<String> = Vec::with_capacity(self.dependencies.len());
        let mut kinds: Vec<String> = Vec::with_capacity(self.dependency_kinds.len());
        for (index, dep) in self.dependencies.iter().enumerate() {
            if keep(dep) {
                deps.push(dep.clone());
                kinds.push(
                    self.dependency_kinds
                        .get(index)
                        .cloned()
                        .unwrap_or_default(),
                );
            }
        }
        self.dependencies = deps;
        self.dependency_kinds = kinds;
    }

    /// Record a mixin class once (mirrors `CompilationUnit.mixins`).
    pub fn add_mixin(&mut self, qname: String) {
        if !self.mixins.contains(&qname) {
            self.mixins.push(qname);
        }
    }

    /// Record an extra (frame) class once.
    pub fn add_extra_class(&mut self, qname: String) {
        if !self.extra_classes.contains(&qname) {
            self.extra_classes.push(qname);
        }
    }

    /// Record the frame classes of every `[Frame(extraClass="…")]` and
    /// `[Frame(factoryClass="…")]` attribute in `text` (ActionScript or the
    /// generated code of an MXML document).
    pub fn record_frame_metadata(&mut self, text: &str) {
        let mut rest = text;
        while let Some(at) = rest.find("[Frame(") {
            let tail = &rest[at..];
            let end = tail.find(']').unwrap_or(tail.len());
            let body = &tail[..end];
            for key in ["extraClass", "factoryClass"] {
                let needle = format!("{key}=\"");
                if let Some(start) = body.find(&needle) {
                    let value = &body[start + needle.len()..];
                    if let Some(close) = value.find('"') {
                        let class = value[..close].to_string();
                        if !class.is_empty() {
                            self.add_extra_class(class);
                        }
                    }
                }
            }
            rest = &tail[end.min(tail.len())..];
        }
    }

    /// Record a resource bundle name once.
    pub fn add_resource_bundle(&mut self, name: String) {
        if !self.resource_bundle_history.contains(&name) {
            self.resource_bundle_history.push(name);
        }
    }
}

/// Attribute bag passed between phases. Mirrors
/// `flex2.compiler.CompilerContext` (string attributes + ASC context slot).
#[derive(Debug, Default)]
pub struct CompilerContext {
    pub attributes: HashMap<String, String>,
    /// Placeholder for ASC's `Context` object reuse across phases.
    pub has_asc_context: bool,
}

impl CompilerContext {
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }
}

/// QName → defining-source registry. Mirrors `flex2.compiler.SymbolTable`
/// (class/style lookup + per-compile ASC data reuse slot).
#[derive(Debug, Default)]
pub struct SymbolTable {
    pub definitions: HashMap<String, String>,
}

impl SymbolTable {
    /// Register a top-level definition; `false` on duplicate (redefinition).
    pub fn define(&mut self, qname: &str, source: &str) -> bool {
        use std::collections::hash_map::Entry;
        match self.definitions.entry(qname.to_string()) {
            Entry::Vacant(e) => {
                e.insert(source.to_string());
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    pub fn lookup(&self, qname: &str) -> Option<&str> {
        self.definitions.get(qname).map(String::as_str)
    }

    /// `SymbolTable.perCompileData.reuse()` — drop per-pass ASC caches.
    pub fn reuse(&mut self) {}
}

/// Mark `units[idx]` as the compile's first interface dependency:
/// it defines an interface, and an already-generated unit recorded
/// an inheritance (`i`) or signature (`s`) edge to one of its
/// interfaces. Only the first such unit is marked.
pub(crate) fn mark_first_interface_dep(units: &mut [CompilationUnit], idx: usize) {
    use crate::Stage;
    if units.iter().any(|unit| unit.interface_first_dep) {
        return;
    }
    let ifaces: Vec<String> = units[idx]
        .class_census
        .iter()
        .filter(|row| row.interface)
        .map(|row| row.dotted.replace(':', "."))
        .collect();
    if ifaces.is_empty() {
        return;
    }
    let hit = units.iter().enumerate().any(|(other_idx, other)| {
        other_idx != idx
            && other.workflow.has(Stage::Generate)
            && other
                .dependencies
                .iter()
                .zip(other.dependency_kinds.iter())
                .any(|(dep, kinds)| {
                    (kinds.contains('i') || kinds.contains('s'))
                        && ifaces.iter().any(|iface| iface == dep)
                })
    });
    if hit {
        units[idx].interface_first_dep = true;
    }
}
