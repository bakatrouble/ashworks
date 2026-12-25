//! Frame-script surfacing + timeline-generator seam for XFL
//! timelines (symbol timelines via `Lowerer::symbol_frame_scripts`
//! in `xfl_sprite`, document main timeline via
//! `document_frame_scripts` here). Reads of flex-xfl's parsed
//! `Frame.script`, plus the dependency-inversion seam: flex-media
//! cannot depend on flex-compiler-core (which owns
//! `ash_abc_emit::emit_timeline_class` and depends on flex-media), so
//! the driving layer injects a boxed generator callback. With no
//! generator (the default), scripted symbols gate exactly as
//! before; with one, a scripted-but-otherwise-lowerable symbol
//! lowers and the generated ABC is recorded for the downstream
//! SymbolClass/DoAbc2 registration step (linker boundary — see
//! the timeline integration notes). Document main
//! timelines follow the same seam when a document package name
//! is supplied (`prepare_document_class`); the record carries
//! the qualified `<pkg>_fla.MainTimeline` name with id 0.

use crate::xfl_place::MAX_NESTING_DEPTH;
use crate::xfl_sprite::FileResolver;
use ash_xfl::{DomDocument, Layer, SymbolItem, Timeline};
use std::collections::{HashMap, HashSet};

/// One timeline frame script (XFL `Actionscript` CDATA).
/// `frame_index` is the 0-based DOMFrame index; the generated
/// ABC frame method is `frame{frame_index + 1}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameScript {
    pub frame_index: u32,
    pub source: String,
}

/// Collect frame scripts over layers (folder children recursed),
/// stable-sorted by frame index. Folder nesting beyond
/// `MAX_NESTING_DEPTH` is truncated (parsed trees are already
/// capped at the same depth in flex-xfl; this guards trees
/// built programmatically).
pub(crate) fn collect_frame_scripts(layers: &[Layer]) -> Vec<FrameScript> {
    fn walk(layer: &Layer, out: &mut Vec<FrameScript>, nesting: usize) {
        if nesting > MAX_NESTING_DEPTH {
            return;
        }
        for frame in &layer.frames {
            if let Some(source) = &frame.script {
                out.push(FrameScript {
                    frame_index: u32::try_from(frame.index).unwrap_or(u32::MAX),
                    source: source.clone(),
                });
            }
        }
        for child in &layer.children {
            walk(child, out, nesting + 1);
        }
    }
    let mut out = Vec::new();
    for layer in layers {
        walk(layer, &mut out, 0);
    }
    out.sort_by_key(|script| script.frame_index);
    out
}

/// Identity of a timeline offered to a [`TimelineGenerator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineIdentity<'a> {
    /// Library symbol, full authored library-path name
    /// (e.g. `glitter/sparkle`). The generator derives the simple
    /// class name (last `/`-component) the way payload's
    /// `emit_timeline_class(class_name, …)` expects.
    Symbol(&'a str),
    /// Document main timeline; carries the document package
    /// name (`<pkg>_fla`, adapter/package-supplied via
    /// `Lowerer::with_document_package` or
    /// `XflPackage::document_package_name`). The generated
    /// document class is `<pkg>_fla.MainTimeline`; payload's
    /// qualified-variant generator consumes this identity (see
    /// integration spec appendix §8). Invoked only when the
    /// package name is known (see `prepare_document_class`).
    Document(&'a str),
}

/// One generation request: timeline identity + frame scripts in
/// frame order. Mirrors payload's
/// `emit_timeline_class(class_name, frames, opts) -> Result<Vec<u8>, String>`
/// input shape (simple-name derivation and `EmitOptions` live in
/// the injected adapter, which owns the compiler-core edge).
/// One stage instance slot of a document timeline: instance
/// name + derived type qname (dotted, e.g.
/// `flash.display.MovieClip`), empty when no type is derivable
/// (see `Lowerer::document_instance_slots` for the rules).
/// Mirrors the payload document variant's `InstanceSlot`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineSlot {
    pub name: String,
    pub type_qname: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineRequest<'a> {
    pub identity: TimelineIdentity<'a>,
    pub frames: &'a [FrameScript],
    /// Stage instance slots for document timelines, in document
    /// order (deduped by name, first wins); empty for symbol
    /// timelines.
    pub instance_slots: &'a [TimelineSlot],
}

/// Boxed timeline-class generator: request → ABC bytes.
/// `None` declines/fails and gates the symbol exactly as a
/// scripted symbol gates today.
pub type TimelineGenerator<'a> = Box<dyn Fn(&TimelineRequest<'_>) -> Option<Vec<u8>> + 'a>;

/// Generated timeline classes: (class name, character id, ABC
/// bytes) triples in generation order (see
/// `Lowerer::timeline_classes`).
pub type TimelineClasses = Vec<(String, u16, Vec<u8>)>;

/// Simple class name of a library-path symbol name (last
/// `/`-component; the stored registration key).
fn simple_class_name(full_name: &str) -> &str {
    full_name.rsplit('/').next().unwrap_or(full_name)
}

/// Outcome of preparing a symbol's timeline class (see
/// `Lowerer::prepare_timeline_class`).
pub(crate) enum TimelinePrep {
    /// No frame scripts: lower normally, generator untouched.
    Scriptless,
    /// Generator produced ABC (simple class name, bytes):
    /// lower with scripts allowed; caller records on success.
    Ready(String, Vec<u8>),
    /// Frame scripts present but owned by an external class the
    /// driver compiles from `scripts/*.as` (authored
    /// `DocumentClass` / symbol linkage class): lower with
    /// scripts allowed, generate nothing.
    ExternallyOwned,
    /// Gate: no generator, or generator declined.
    Gated,
}

impl<'a> crate::xfl_sprite::Lowerer<'a> {
    #[must_use]
    pub fn new(symbols: &'a [SymbolItem]) -> Self {
        Self::new_with_resolver(symbols, None)
    }

    /// Lowerer with a package-relative file resolver for bitmap
    /// instances (`DOMBitmapInstance` sources resolve through it;
    /// `None` or a miss gates those symbols exactly as before).
    #[must_use]
    pub fn new_with_resolver(
        symbols: &'a [SymbolItem],
        file_resolver: Option<FileResolver<'a>>,
    ) -> Self {
        Self {
            next_id: 1,
            shape_ids: HashMap::new(),
            font_ids: HashMap::new(),
            shared_fonts: HashMap::new(),
            sprite_ids: HashMap::new(),
            graphic_variants: HashMap::new(),
            bitmap_ids: HashMap::new(),
            jpeg_ids: HashMap::new(),
            imported_jpeg_ids: HashMap::new(),
            bitmap_media: HashMap::new(),
            bitmap_hrefs: HashMap::new(),
            sound_chars: HashMap::new(),
            sound_sources: HashMap::new(),
            frame_rate: 24.0,
            publish_settings: None,
            in_progress: HashSet::new(),
            defs: Vec::new(),
            symbols: symbols
                .iter()
                .filter_map(|s| s.name.as_deref().map(|n| (n, s)))
                .collect(),
            file_resolver,
            timeline_generator: None,
            document_package: None,
            authored_document_class: None,
            linkage_bindings: Vec::new(),
            generated_classes: Vec::new(),
            library_fonts: HashMap::new(),
            registration_gates: Vec::new(),
            project_fonts: HashMap::new(),
            font_gate_reason: None,
            morph_fallbacks: Vec::new(),
        }
    }

    /// Frame scripts of a symbol's timeline, in frame order
    /// (stable across layers sharing an index). Pure read of the
    /// parsed timeline: no lowering, no gating change — scripted
    /// symbols gate in `symbol_sprite` unless a timeline
    /// generator is injected (see the seam above); the tween
    /// wall is separately addressed.
    #[must_use]
    pub fn symbol_frame_scripts(&self, symbol: &SymbolItem) -> Vec<FrameScript> {
        symbol
            .timeline
            .as_ref()
            .map_or_else(Vec::new, |timeline| collect_frame_scripts(&timeline.layers))
    }

    /// Lowerer with a timeline-class generator (see
    /// [`TimelineGenerator`]); `None` gates scripted symbols
    /// exactly as `new` does.
    #[must_use]
    pub fn new_with_timeline_generator(
        symbols: &'a [SymbolItem],
        generator: Option<TimelineGenerator<'a>>,
    ) -> Self {
        let mut lowerer = Self::new_with_resolver(symbols, None);
        lowerer.timeline_generator = generator;
        lowerer
    }

    /// Attach (or replace) the timeline-class generator —
    /// combinable with `new_with_resolver` for drivers that
    /// supply both a file resolver and a generator.
    #[must_use]
    pub fn with_timeline_generator(mut self, generator: TimelineGenerator<'a>) -> Self {
        self.timeline_generator = Some(generator);
        self
    }

    /// Supply the document package name (`<pkg>_fla`) for
    /// document-timeline generation. Without it, scripted
    /// documents gate exactly as before (zero generator
    /// invocations). Drivers derive it from the package path
    /// (`XflPackage::document_package_name`) or supply the
    /// authored-stem form as an explicit override when the
    /// extracted path's case differs (integration spec §8.3).
    #[must_use]
    pub fn with_document_package(mut self, document_package: String) -> Self {
        self.document_package = Some(document_package);
        self
    }

    /// Timeline classes generated during lowering, in lowering
    /// order: (class name, character id, ABC bytes) — the triple
    /// binds directly to a downstream
    /// `SymbolClassLink { id, class_name }` + `DoAbc2` entry.
    /// Symbol records carry the simple class name + sprite id;
    /// document records carry the qualified
    /// `<pkg>_fla.MainTimeline` name + id 0 (root convention).
    /// Recorded only for content that lowered successfully.
    /// NOT yet registered: emitting those tags in the final SWF
    /// is the linker/compiler-core wiring step (integration spec).
    #[must_use]
    pub fn timeline_classes(&self) -> &[(String, u16, Vec<u8>)] {
        &self.generated_classes
    }

    /// Record one generated timeline class (success path only).
    pub(crate) fn record_timeline_class(&mut self, name: String, id: u16, abc: Vec<u8>) {
        self.generated_classes.push((name, id, abc));
    }

    /// Machine-readable gate reasons recorded during lowering
    /// (additive; the generator closure is unchanged).
    #[must_use]
    pub fn registration_gates(&self) -> &[crate::xfl_registration::RegistrationGate] {
        &self.registration_gates
    }

    fn gate(&mut self, reason: crate::xfl_registration::RegistrationGate) {
        self.registration_gates.push(reason);
    }

    /// Invoke the injected generator for one symbol's scripts.
    fn generate_timeline_class(
        &self,
        symbol_name: &str,
        frames: &[FrameScript],
    ) -> Option<Vec<u8>> {
        let generator = self.timeline_generator.as_ref()?;
        let request = TimelineRequest {
            identity: TimelineIdentity::Symbol(symbol_name),
            frames,
            instance_slots: &[],
        };
        generator(&request)
    }

    /// Invoke the injected generator for a document's scripts.
    fn generate_document_class(
        &self,
        document_package: &str,
        frames: &[FrameScript],
        instance_slots: &[TimelineSlot],
    ) -> Option<Vec<u8>> {
        let generator = self.timeline_generator.as_ref()?;
        let request = TimelineRequest {
            identity: TimelineIdentity::Document(document_package),
            frames,
            instance_slots,
        };
        generator(&request)
    }

    /// Decide a symbol timeline's script handling before
    /// lowering: scriptless → proceed; scripted → invoke the
    /// generator exactly once. Tweened timelines included:
    /// frame scripts are frame-entry hooks (Java
    /// `addFrameScript` class generation), orthogonal to
    /// tween interpolation, and Flash publishes both on the
    /// same symbol.
    pub(crate) fn prepare_timeline_class(
        &mut self,
        symbol_name: &str,
        timeline: &Timeline,
        linkage_class: Option<&str>,
    ) -> TimelinePrep {
        let scripts = collect_frame_scripts(&timeline.layers);
        if scripts.is_empty() {
            return TimelinePrep::Scriptless;
        }
        // Linkage-owned scripts live in the exported class file
        // the driver compiles; generating a simple-name twin
        // would double-bind the sprite.
        if linkage_class.is_some() {
            return TimelinePrep::ExternallyOwned;
        }
        let identity = format!("Symbol:{symbol_name}");
        if self.timeline_generator.is_none() {
            self.gate(crate::xfl_registration::RegistrationGate::NoGenerator { identity });
            return TimelinePrep::Gated;
        }
        if let Some(abc) = self.generate_timeline_class(symbol_name, &scripts) {
            TimelinePrep::Ready(simple_class_name(symbol_name).to_string(), abc)
        } else {
            self.gate(crate::xfl_registration::RegistrationGate::GeneratorDeclined { identity });
            TimelinePrep::Gated
        }
    }

    /// Decide a document main timeline's script handling before
    /// lowering, mirroring `prepare_timeline_class`: scriptless
    /// → proceed; scripted (tweened included, see there) →
    /// invoke exactly once, but only when a document package
    /// name was supplied (`with_document_package`) — unknown
    /// package name gates with zero invocations, exactly as
    /// documents gate today.
    pub(crate) fn prepare_document_class(&mut self, document: &DomDocument) -> TimelinePrep {
        let scripts = document_frame_scripts(document);
        if scripts.is_empty() {
            return TimelinePrep::Scriptless;
        }
        // Authored DocumentClass: the driver compiles it (with
        // its frame scripts) from `scripts/*.as`; no generated
        // `MainTimeline` twin.
        if self.authored_document_class.is_some() {
            return TimelinePrep::ExternallyOwned;
        }
        let Some(main) = document.timelines.first() else {
            self.gate(crate::xfl_registration::RegistrationGate::NoTimeline);
            return TimelinePrep::Gated;
        };
        let Some(document_package) = self.document_package.as_deref().map(str::to_string) else {
            self.gate(crate::xfl_registration::RegistrationGate::NoDocumentPackage);
            return TimelinePrep::Gated;
        };
        let identity = format!("Document:{document_package}");
        if self.timeline_generator.is_none() {
            self.gate(crate::xfl_registration::RegistrationGate::NoGenerator {
                identity: identity.clone(),
            });
            return TimelinePrep::Gated;
        }
        let slots = self.document_instance_slots(main);
        if let Some(abc) = self.generate_document_class(&document_package, &scripts, &slots) {
            TimelinePrep::Ready(format!("{document_package}.MainTimeline"), abc)
        } else {
            self.gate(crate::xfl_registration::RegistrationGate::GeneratorDeclined { identity });
            TimelinePrep::Gated
        }
    }
}

/// Frame scripts of a document's main timelines (one per
/// scene), in global frame order: each scene's scripts are
/// offset by the cumulative frame count of prior scenes.
/// Pure read; gating unchanged (see `prepare_document_class`).
#[must_use]
pub fn document_frame_scripts(document: &DomDocument) -> Vec<FrameScript> {
    let mut out = Vec::new();
    let mut offset: u32 = 0;
    for timeline in &document.timelines {
        for mut script in collect_frame_scripts(&timeline.layers) {
            script.frame_index = script.frame_index.saturating_add(offset);
            out.push(script);
        }
        offset = offset.saturating_add(
            u32::try_from(crate::xfl_document::layer_frame_count(&timeline.layers))
                .unwrap_or(u32::MAX),
        );
    }
    out.sort_by_key(|script| script.frame_index);
    out
}
