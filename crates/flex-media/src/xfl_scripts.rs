//! Read-only frame-script surfacing for XFL timelines (symbol
//! timelines via `Lowerer::symbol_frame_scripts` in
//! `xfl_sprite`, document main timeline via
//! `document_frame_scripts` here). Pure reads of flex-xfl's
//! parsed `Frame.script`: no lowering, no gating change — the
//! compiler lane's timeline-class generation consumes this data.

use crate::xfl_place::MAX_NESTING_DEPTH;
use flex_xfl::{DomDocument, Layer};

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
