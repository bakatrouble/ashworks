//! Compilation units and their attribute/symbol tables.

use serde::{Deserialize, Serialize};

use crate::resolve_state::UnitResolveState;

pub mod deps;
pub(crate) use deps::mark_first_interface_dep;
pub use deps::{Dependency, Deps};
pub mod diags;
pub use diags::{Diagnostic, Diags};

// `SymbolTable` lives in `resolve_state.rs` (with its MultiName cache);
// re-exported here so `crate::unit::SymbolTable` keeps its path.
pub use crate::resolve_state::SymbolTable;
use crate::{GeneratedKind, Source, Workflow};

/// Per-unit compiler state. Mirrors `flex2.compiler.CompilationUnit`:
/// one `Source` + syntax tree placeholder + [`CompilerContext`] +
/// workflow bits + codegen bytes placeholder.
#[derive(Debug, Clone)]
pub struct CompilationUnit {
    pub source_name: String,
    pub workflow: Workflow,
    pub context: CompilerContext,
    /// ABC image bytes (`None` until `generate` runs).
    pub bytes: Option<Vec<u8>>,
    /// Declared top-level definitions (QNames) — feeds the inheritance graph.
    pub definitions: Vec<String>,
    /// `(package, short)` pairs this unit defines (forward-reference census).
    pub defined_classes: Vec<(String, String)>,
    /// Dependency metadata (list, census sets, placeholders,
    /// implements ordinal; see [`Deps`]).
    pub deps: Deps,
    /// Parse-time class census for the cross-unit class table.
    pub class_census: Vec<abc::emitter::ClassCensus>,
    /// Same-compilation classes from other units, filled pre-`generate`.
    pub external_classes: std::sync::Arc<abc::emitter::ExternalClasses>,
    /// Unresolved MultiName sets + histories the driver's resolve phases
    /// own (see `resolve_state.rs`; Java's `inheritance`/`namespaces`/
    /// `types` sets and `*History` maps, `CompilationUnit.java:176-195`).
    /// Adapters populate them at the `As3Compiler` transfer points; empty
    /// for adapters that record already-qualified QName dependencies.
    pub resolve_state: UnitResolveState,
    /// Generated ActionScript text (MXML/CSS emitters, ASC lowering render).
    /// Diagnostic copy only — link input is [`CompilationUnit::bytes`].
    pub generated_text: Option<String>,
    /// Non-fatal diagnostics collected by sub-compiler passes.
    pub diags: Diags,
    /// Mixin classes announced by `[Mixin]` metadata or style sources
    /// (mirrors `CompilationUnit.mixins`, consulted by the loader
    /// `info()` mixin list).
    pub mixins: Vec<String>,
    /// `[Frame(...)]` classes announced (link roots of the frame export).
    pub extra_classes: Vec<String>,
    /// Resource bundle names from `[ResourceBundle("…")]` metadata
    /// (mirrors `CompilationUnit.resourceBundleHistory`).
    pub resource_bundle_history: Vec<String>,
    /// `[RequiresLicense]` `(id, handler)` reqs (`licensedClassReqs`).
    pub licensed_class_reqs: Vec<(String, String)>,
    /// Resolved resource-bundle definitions (`resourceBundles`), filled
    /// by `checkResourceBundles` (`CompilerAPI.java:4370-4393`).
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
    /// merged component view)` per tag, built in `parse1`.
    pub mxml_components: Vec<(String, flex_mxml::r#gen::ComponentInfo)>,
    /// Definition names known at `parse1` (SWC seeds).
    pub mxml_known_defs: Vec<String>,
    /// Source-path probes `parse1` touched (slice 9 recording).
    pub parse_probes: Vec<crate::resolve::ProbeRecord>,
    /// Files spliced in by `include "…"` (transitive, canonical paths;
    /// `Source.addFileIncludes`, `SyntaxTreeEvaluator.java:178`): part
    /// of this unit, never staged as units of their own.
    pub file_includes: Vec<String>,
    /// Creation-site role copied from the unit's `Source`
    /// ([`GeneratedKind`]): post-compile consumers (version check,
    /// styles dep wiring) branch on this, never on `source_name`.
    pub generated_kind: GeneratedKind,
    /// File-private namespace rank (driver-assigned before
    /// `generate`): index in sorted source-name order, stamp
    /// excluded; see `docs/workflow/file-private-namespaces.md`.
    pub file_private_rank: Option<u32>,
}

/// One generated embed asset class source (`EmbedEvaluator` carrier):
/// qualified class name, inline AS3 source, and the creation-site
/// role the prelink stamps on the compiled unit's `Source`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitEmbedClass {
    pub qname: String,
    pub code: String,
    pub kind: GeneratedKind,
}

/// One `[Embed]` asset a unit declares: the synthetic class its variable is
/// bound to, and the ordered `[Embed]` args (`source` first, then `symbol`
/// when present, then the rest).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitEmbed {
    pub class_name: String,
    pub args: Vec<(String, String)>,
}

/// One movie asset a unit contributes: the class name the symbol binds to
/// (`SymbolClass`), the MIME the linker routes on, and the raw source bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitImage {
    pub source: String,
    pub bytes: Vec<u8>,
}

impl CompilationUnit {
    /// Fresh unit for `source` (Java `new CompilationUnit(s)`); public for tests.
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
            deps: Deps::new(),
            class_census: Vec::new(),
            external_classes: std::sync::Arc::default(),
            generated_text: None,
            diags: Diags::new(),
            mixins: Vec::new(),
            extra_classes: Vec::new(),
            resource_bundle_history: Vec::new(),
            licensed_class_reqs: Vec::new(),
            resource_bundles: Vec::new(),
            assets: Vec::new(),
            embeds: Vec::new(),
            embed_classes: Vec::new(),
            mxml_components: Vec::new(),
            mxml_known_defs: Vec::new(),
            parse_probes: Vec::new(),
            file_includes: Vec::new(),
            generated_kind: source.generated_kind,
            file_private_rank: None,
        }
    }

    /// Record a definition once (mirrors `SymbolTable` duplicate tolerance).
    pub fn add_definition(&mut self, qname: String) {
        if !self.definitions.contains(&qname) {
            self.definitions.push(qname);
        }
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

    /// Record the frame classes of every `[Frame(...)]` attribute in
    /// `text` (see [`frame_metadata_deltas`]).
    pub fn record_frame_metadata(&mut self, text: &str) {
        let (extras, loader) = frame_metadata_deltas(text);
        for class in extras {
            self.add_extra_class(class);
        }
        if let Some(class) = loader {
            self.context.set("frame.loader_class", class);
        }
    }

    /// Record a `[RequiresLicense]` requirement once (mirrors
    /// `CompilationUnit.licensedClassReqs.put`).
    pub fn add_license_req(&mut self, id: String, handler: String) {
        if !self.licensed_class_reqs.iter().any(|(i, _)| i == &id) {
            self.licensed_class_reqs.push((id, handler));
        }
    }

    /// Record a resource bundle name once.
    pub fn add_resource_bundle(&mut self, name: String) {
        if !self.resource_bundle_history.contains(&name) {
            self.resource_bundle_history.push(name);
        }
    }
}

/// `[Frame(...)]` deltas in `text`: extra classes in encounter
/// order plus the last `factoryClass` (`SyntaxTreeEvaluator.java:
/// 571-582`; the port's `loaderClass` rides the `frame.loader_class`
/// context). Slice-6 record phase collects these without a unit.
pub(crate) fn frame_metadata_deltas(text: &str) -> (Vec<String>, Option<String>) {
    let mut extras = Vec::new();
    let mut loader = None;
    let mut rest = text;
    while let Some(at) = rest.find("[Frame(") {
        let tail = &rest[at..];
        let end = tail.find(']').unwrap_or(tail.len());
        let body = &tail[..end];
        if let Some(class) = frame_metadata_value(body, "extraClass") {
            extras.push(class);
        }
        if let Some(class) = frame_metadata_value(body, "factoryClass") {
            loader = Some(class);
        }
        rest = &tail[end.min(tail.len())..];
    }
    (extras, loader)
}

/// One `[Frame(…)]` attribute value, e.g. `extraClass` or `factoryClass`.
fn frame_metadata_value(body: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = body.find(&needle)? + needle.len();
    let close = body[start..].find('"')?;
    let value = &body[start..start + close];
    (!value.is_empty()).then(|| value.to_string())
}

pub mod context;
pub use context::CompilerContext;

/// Flag synthetic MXML renderer units for generate.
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
