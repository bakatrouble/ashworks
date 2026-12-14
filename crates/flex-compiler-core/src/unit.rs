//! Compilation units and their attribute/symbol tables.

use std::collections::HashMap;

use crate::resolve_state::UnitResolveState;

// `SymbolTable` lives in `resolve_state.rs` (with its MultiName cache);
// re-exported here so `crate::unit::SymbolTable` keeps its path.
pub use crate::resolve_state::SymbolTable;
use crate::{GeneratedKind, Source, Workflow};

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
    /// Classes the reference joint compile leaves as placeholder
    /// package slots (script slot `0`, runtime self-lookup): filled
    /// by the driver before `generate` (forward references), and by
    /// the MXML adapter during `generate` for a document host with
    /// inline-component companions.
    pub placeholders: Vec<String>,
    /// First interface-defining unit with an `i`/`s` edge from an earlier
    /// unit, whose script-init takes the `getscopeobject` publish shape.
    pub interface_first_dep: bool,
    pub implements_interfaces: Vec<String>,
    pub implements_entry_ordinal: usize,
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
    /// Unresolved MultiName sets + histories the driver's resolve phases
    /// own (see `resolve_state.rs`; Java's `inheritance`/`namespaces`/
    /// `types` sets and `*History` maps, `CompilationUnit.java:176-195`).
    /// Adapters populate them at the `As3Compiler` transfer points; empty
    /// for adapters that record already-qualified QName dependencies.
    pub resolve_state: UnitResolveState,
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
    /// Resolved resource-bundle definitions this unit depends on
    /// (mirrors `CompilationUnit.resourceBundles`): the top-level
    /// definitions of the compiled bundle units named in
    /// `resource_bundle_history`, filled by the driver's
    /// `checkResourceBundles` pass (`CompilerAPI.java:4370-4393`;
    /// `CULinkable.java:47` unions them into the script's deps).
    pub resource_bundles: Vec<String>,
    /// Movie assets this unit registers (mirrors `CompilationUnit.getAssets()`
    /// as the FXG transcoder uses it): the component class bound to the
    /// payload the linker transcodes into a SWF symbol.
    pub assets: Vec<UnitAsset>,
    /// `[Embed]` assets the unit declares (flex-as3 `EmbedAsset`), in source
    /// order; the linker transcodes them into the movie.
    pub embeds: Vec<UnitEmbed>,
    /// Generated embed asset classes the driver compiles as extra
    /// units, each with its creation-site [`GeneratedKind`].
    pub embed_classes: Vec<UnitEmbedClass>,
    /// MXML component table for attribute validation: `(class qname,
    /// merged component view)` for every component tag in this document,
    /// built in `parse1` when SWC definitions are seeded. Empty keeps the
    /// unchecked lowering.
    pub mxml_components: Vec<(String, flex_mxml::r#gen::ComponentInfo)>,
    /// Definition names known at `parse1` (SWC seeds), for the component
    /// existence half of validation.
    pub mxml_known_defs: Vec<String>,
    /// Creation-site role copied from the unit's `Source`
    /// ([`GeneratedKind`]): post-compile consumers (version check,
    /// styles dep wiring) branch on this, never on `source_name`.
    pub generated_kind: GeneratedKind,
    /// Exact file-private namespace ticket for this unit (the
    /// reference `Context.statics.ticket_count` value at the unit's
    /// `analyze1` execution), assigned by the PreLink ticket
    /// simulation before `generate` and handed to the emitter
    /// verbatim. `None` when no simulation ran (hermetic/no-SWC
    /// compiles keep the emitter's counter-initial naming).
    pub file_private_ticket: Option<u32>,
}

/// One generated embed asset class source (`EmbedEvaluator` carrier):
/// qualified class name, inline AS3 source, and the creation-site
/// role the prelink stamps on the compiled unit's `Source`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitEmbedClass {
    pub qname: String,
    pub code: String,
    pub kind: GeneratedKind,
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
    /// Fresh unit for `source`, mirroring Java's `new CompilationUnit(s)`.
    /// Public so driver-scheduling tests can build synthetic workflows.
    #[must_use]
    pub fn for_source(source: &Source) -> Self {
        CompilationUnit {
            source_name: source.name.clone(),
            resolve_state: crate::UnitResolveState::default(),
            workflow: Workflow::default(),
            context: CompilerContext::default(),
            bytes: None,
            definitions: Vec::new(),
            defined_classes: Vec::new(),
            referenced_names: std::collections::HashSet::new(),
            placeholders: Vec::new(),
            interface_first_dep: false,
            implements_interfaces: Vec::new(),
            implements_entry_ordinal: 0,
            class_census: Vec::new(),
            external_classes: abc::emitter::ExternalClasses::default(),
            dependencies: Vec::new(),
            dependency_kinds: Vec::new(),
            generated_text: None,
            diagnostics: Vec::new(),
            mixins: Vec::new(),
            extra_classes: Vec::new(),
            resource_bundle_history: Vec::new(),
            resource_bundles: Vec::new(),
            assets: Vec::new(),
            embeds: Vec::new(),
            embed_classes: Vec::new(),
            mxml_components: Vec::new(),
            mxml_known_defs: Vec::new(),
            generated_kind: source.generated_kind,
            file_private_ticket: None,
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
            // `SyntaxTreeEvaluator.processFrameMetaData`
            // (`SyntaxTreeEvaluator.java:571-582`): `extraClass` joins
            // `unit.extraClasses`, while `factoryClass` sets `unit.loaderClass`
            // (`:574-577`) — a separate field that must not be seeded as an
            // extra frame class. The port carries `loaderClass` in the
            // `frame.loader_class` context (distinct from the `mxml.frame_factory`
            // base recorded by `adapters/mxml/frame_factory.rs:35`).
            if let Some(class) = frame_metadata_value(body, "extraClass") {
                self.add_extra_class(class);
            }
            if let Some(class) = frame_metadata_value(body, "factoryClass") {
                self.context.set("frame.loader_class", class);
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

/// One `[Frame(…)]` attribute value, e.g. `extraClass` or `factoryClass`.
fn frame_metadata_value(body: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = body.find(&needle)? + needle.len();
    let close = body[start..].find('"')?;
    let value = &body[start..start + close];
    (!value.is_empty()).then(|| value.to_string())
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

/// Flag synthetic MXML renderer units for generate (see
/// `renderer_units::record` for the Java staging): document-kind
/// namespace loads, the early-generated allocated-slot fact for
/// file-backed renderers (`placeholders::early_generated_class`),
/// and the Java source identity copied from the host context.
pub(crate) fn fill_extra_unit_context(units: &mut [CompilationUnit], idx: usize) {
    let Some(stem) = units[idx].source_name.strip_suffix("-generated.as") else {
        return;
    };
    let key = format!("mxml.extra_unit.{stem}");
    let early_key = format!("mxml.extra_early.{stem}");
    let source_key = format!("mxml.extra_source.{stem}");
    let emit_key = format!("mxml.extra_emit_source.{stem}");
    let (mut is_extra, mut is_early) = (false, false);
    let mut found: [Option<String>; 2] = [None, None];
    for (j, other) in units.iter().enumerate() {
        if j == idx {
            continue;
        }
        is_extra |= other.context.get(&key).is_some();
        is_early |= other.context.get(&early_key).is_some();
        for (slot, src_key) in found.iter_mut().zip([&source_key, &emit_key]) {
            if let Some(value) = other.context.get(src_key) {
                *slot = Some(value.to_string());
            }
        }
    }
    if is_extra {
        units[idx].context.set("mxml.extra_document", "true");
        // Java source identity (see `renderer_units::record`).
        for (name, value) in ["mxml.extra_source", "mxml.extra_emit_source"]
            .into_iter()
            .zip(found)
        {
            if let Some(value) = value {
                units[idx].context.set(name, value);
            }
        }
    }
    if is_early {
        units[idx].context.set("mxml.extra_early", "true");
    }
}
