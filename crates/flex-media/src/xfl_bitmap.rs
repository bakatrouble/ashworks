//! Document entry points (`lower_document[_with_package]`) and
//! bitmap-instance lowering for the XFL `Lowerer`: package-
//! relative `DOMBitmapInstance` sources resolve through the
//! lowerer's file resolver and publish as `DefineBitsLossless`
//! (v2, premultiplied ARGB via the existing `transcode_png`
//! machinery — the Java `LosslessImageTranscoder` path). A
//! missing resolver or file gates exactly as before. Paired
//! byte reproduction is NOT claimed: the corpus packages carry
//! no image files (paired shade char is JPEG3+alpha, whose
//! encoding remains pinned separately).

use crate::xfl_place::{Placement, compose, cxform, swf_matrix};
use crate::xfl_sprite::{FileResolver, Lowerer};
use flex_xfl::{DomDocument, Matrix2d, SymbolItem, TimelineElement};
use std::collections::HashMap;

/// Lower a document's main timeline with the symbols-only
/// lowerer (no file resolver; bitmap instances gate).
#[must_use]
pub fn lower_document<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
) -> Option<Vec<swf::Tag<'a>>> {
    let mut lowerer = Lowerer::new(symbols);
    let main = document.timelines.first()?;
    let (mut tags, _) = lowerer.timeline_tags(main, 0, false)?;
    let mut out = std::mem::take(&mut lowerer.defs);
    out.append(&mut tags);
    Some(out)
}

/// Like `lower_document`, with bitmap-instance sources resolved
/// against an XFL package (`XflPackage::read`). Missing files
/// gate exactly as in the resolverless path.
#[must_use]
pub fn lower_document_with_package<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a flex_xfl::XflPackage,
) -> Option<Vec<swf::Tag<'a>>> {
    let resolver: FileResolver<'a> = Box::new(move |name: &str| package.read(name).ok());
    let mut lowerer = Lowerer::new_with_resolver(symbols, Some(resolver));
    let main = document.timelines.first()?;
    let (mut tags, _) = lowerer.timeline_tags(main, 0, false)?;
    let mut out = std::mem::take(&mut lowerer.defs);
    out.append(&mut tags);
    Some(out)
}

impl<'a> Lowerer<'a> {
    /// Bitmap character for one package-relative source, deduped
    /// by (width, height, zlib payload). `None` gates: no resolver,
    /// missing file, or undecodable bytes.
    pub(crate) fn bitmap_char(&mut self, source: &str) -> Option<u16> {
        let bytes = self.file_resolver.as_ref()?(source)?;
        let asset = crate::image::transcode_png(&bytes).ok()?;
        let zlib = crate::zlib::zlib_compress_best(&asset.argb);
        let key = (asset.width, asset.height, zlib.clone());
        if let Some(id) = self.bitmap_ids.get(&key) {
            return Some(*id);
        }
        let id = self.alloc()?;
        self.bitmap_ids.insert(key, id);
        // Tags borrow with the input lifetime; the generated
        // payload is leaked (few chars per run; same pattern as
        // `initial_text` in xfl_text).
        let data: &'a [u8] = Box::leak(zlib.into_boxed_slice());
        self.defs
            .push(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                version: 2,
                id,
                format: swf::BitmapFormat::Rgb32,
                width: asset.width,
                height: asset.height,
                data,
            }));
        Some(id)
    }

    /// Placement for one bitmap-instance element in a sprite
    /// timeline (extracted from `place_element`): resolved
    /// char + composed matrix/cxform/name/filters; no clip or
    /// blend (blend stays gated off bitmaps by the caller).
    #[allow(
        clippy::too_many_arguments,
        reason = "placement helper carries slot accumulators like place_element"
    )]
    pub(crate) fn place_bitmap_element(
        &mut self,
        element: &'a TimelineElement,
        parent: &Matrix2d,
        depth: u16,
        active: &mut HashMap<u16, Placement<'a>>,
        filters: Option<Vec<swf::Filter>>,
    ) -> Option<()> {
        let reference = element.bitmap_item_ref.as_deref()?;
        let character = self.bitmap_char(reference)?;
        let own = element.matrix.unwrap_or_default();
        let color_transform = element.color.as_ref().and_then(cxform);
        active.insert(
            depth,
            Placement {
                character,
                matrix: swf_matrix(&compose(parent, &own)),
                color_transform,
                name: element.name.as_deref(),
                filters,
                clip_depth: None,
                blend_mode: None,
            },
        );
        Some(())
    }
}
