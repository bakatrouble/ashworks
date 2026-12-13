//! Frame-script surfacing + timeline-generator seam for XFL
//! timelines (symbol timelines via `Lowerer::symbol_frame_scripts`
//! in `xfl_sprite`, document main timeline via
//! `document_frame_scripts` here). Reads of flex-xfl's parsed
//! `Frame.script`, plus the dependency-inversion seam: flex-media
//! cannot depend on flex-compiler-core (which owns
//! `abc_emit::emit_timeline_class` and depends on flex-media), so
//! the driving layer injects a boxed generator callback. With no
//! generator (the default), scripted symbols gate exactly as
//! before; with one, a scripted-but-otherwise-lowerable symbol
//! lowers and the generated ABC is recorded for the downstream
//! SymbolClass/DoAbc2 registration step (linker boundary — see
//! `/tmp/opencode/timeline-integration-spec.md`).

use crate::xfl_place::MAX_NESTING_DEPTH;
use flex_xfl::{DomDocument, Layer, SymbolItem, Timeline};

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
    /// Document main timeline; carries the timeline's authored
    /// name when present. Not yet invoked by flex-media: the
    /// document class is qualified (`<pkg>_fla.MainTimeline`),
    /// which payload's simple-name generator cannot emit, and
    /// flex-media has no package `.fla` name to form it from —
    /// document-side boundary pinned in the integration spec.
    Document(Option<&'a str>),
}

/// One generation request: timeline identity + frame scripts in
/// frame order. Mirrors payload's
/// `emit_timeline_class(class_name, frames, opts) -> Result<Vec<u8>, String>`
/// input shape (simple-name derivation and `EmitOptions` live in
/// the injected adapter, which owns the compiler-core edge).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineRequest<'a> {
    pub identity: TimelineIdentity<'a>,
    pub frames: &'a [FrameScript],
}

/// Boxed timeline-class generator: request → ABC bytes.
/// `None` declines/fails and gates the symbol exactly as a
/// scripted symbol gates today.
pub type TimelineGenerator<'a> = Box<dyn Fn(&TimelineRequest<'_>) -> Option<Vec<u8>> + 'a>;

/// Simple class name of a library-path symbol name (last
/// `/`-component; the stored registration key).
fn simple_class_name(full_name: &str) -> &str {
    full_name.rsplit('/').next().unwrap_or(full_name)
}

/// Whether any frame of the timeline carries a tween (the
/// pre-existing tween gate, scanned before the generator is
/// invoked so tweened+scripted timelines never call it).
fn timeline_has_tween(timeline: &Timeline) -> bool {
    let mut flat = Vec::new();
    let mut counter = 0usize;
    if crate::xfl_mask::flatten_indexed(&timeline.layers, &mut flat, &mut counter, 0).is_none() {
        return true;
    }
    flat.iter()
        .any(|f| f.layer.frames.iter().any(|fr| fr.tween_type.is_some()))
}

/// Outcome of preparing a symbol's timeline class (see
/// `Lowerer::prepare_timeline_class`).
pub(crate) enum TimelinePrep {
    /// No frame scripts: lower normally, generator untouched.
    Scriptless,
    /// Generator produced ABC (simple class name, bytes):
    /// lower with scripts allowed; caller records on success.
    Ready(String, Vec<u8>),
    /// Gate: tween present, no generator, or generator declined.
    Gated,
}

impl<'a> crate::xfl_sprite::Lowerer<'a> {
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

    /// Timeline classes generated during lowering, in lowering
    /// order: (simple class name, sprite character id, ABC
    /// bytes) — the triple binds directly to a downstream
    /// `SymbolClassLink { id, class_name }` + `DoAbc2` entry.
    /// Recorded only for sprites that lowered successfully.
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
        };
        generator(&request)
    }

    /// Decide a symbol timeline's script handling before
    /// lowering: scriptless → proceed; tweened → gate without
    /// invoking the generator (sparkle double-gate); scripted →
    /// invoke the generator exactly once.
    pub(crate) fn prepare_timeline_class(
        &self,
        symbol_name: &str,
        timeline: &Timeline,
    ) -> TimelinePrep {
        let scripts = collect_frame_scripts(&timeline.layers);
        if scripts.is_empty() {
            return TimelinePrep::Scriptless;
        }
        if timeline_has_tween(timeline) {
            return TimelinePrep::Gated;
        }
        match self.generate_timeline_class(symbol_name, &scripts) {
            Some(abc) => TimelinePrep::Ready(simple_class_name(symbol_name).to_string(), abc),
            None => TimelinePrep::Gated,
        }
    }
}

/// Frame scripts of a document's main timeline (the first
/// timeline, mirroring `lower_document`), in frame order. Pure
/// read of the parsed document: no gating change — scripted
/// main timelines still gate in `lower_document` until the
/// compiler lane consumes this data (timeline-class generation
/// for the document class, e.g. `*_fla.MainTimeline`).
#[must_use]
pub fn document_frame_scripts(document: &DomDocument) -> Vec<FrameScript> {
    document
        .timelines
        .first()
        .map_or_else(Vec::new, |timeline| collect_frame_scripts(&timeline.layers))
}
