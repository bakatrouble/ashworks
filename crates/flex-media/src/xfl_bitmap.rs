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
use crate::xfl_scripts::{TimelineClasses, TimelineGenerator, TimelinePrep};
use crate::xfl_sprite::{FileResolver, Lowerer};
use flex_xfl::{DomDocument, Matrix2d, SymbolItem, TimelineElement};
use std::collections::HashMap;

impl<'a> Lowerer<'a> {
    /// Lower a document's main timeline (the first timeline,
    /// mirroring `lower_document`) through this lowerer's
    /// resolver/generator configuration. With a timeline
    /// generator and a supplied document package
    /// (`with_document_package`), a scripted main timeline
    /// invokes the generator once (see
    /// `prepare_document_class`) and the generated document
    /// class is recorded in `timeline_classes()` as
    /// (`<pkg>_fla.MainTimeline`, 0, abc) on success; without
    /// either, scripted documents gate exactly as before.
    /// Consumes this lowerer's accumulated `defs`.
    pub fn document_tags(&mut self, document: &'a DomDocument) -> Option<Vec<swf::Tag<'a>>> {
        let main = document.timelines.first()?;
        let pending_class = match self.prepare_document_class(document) {
            TimelinePrep::Scriptless => None,
            TimelinePrep::Ready(class_name, abc) => Some((class_name, abc)),
            TimelinePrep::Gated => return None,
        };
        let allow_scripts = pending_class.is_some();
        let (mut tags, _) = self.timeline_tags(main, 0, allow_scripts)?;
        if let Some((class_name, abc)) = pending_class {
            self.record_timeline_class(class_name, 0, abc);
        }
        let mut out = std::mem::take(&mut self.defs);
        out.append(&mut tags);
        Some(out)
    }
}

/// Lower a document's main timeline with the symbols-only
/// lowerer (no file resolver; bitmap instances gate).
#[must_use]
pub fn lower_document<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
) -> Option<Vec<swf::Tag<'a>>> {
    Lowerer::new(symbols).document_tags(document)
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
    Lowerer::new_with_resolver(symbols, Some(resolver)).document_tags(document)
}

/// Like `lower_document`, with a timeline generator and an
/// explicitly supplied document package name (`<pkg>_fla`;
/// override path for when the extracted package path's case
/// differs from the authored stem). On success returns the
/// document tags plus generated timeline classes
/// (`(<pkg>_fla.MainTimeline, 0, abc)`); scripted documents
/// gate exactly as `lower_document` when the generator
/// declines.
#[must_use]
pub fn lower_document_with_generator<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    generator: TimelineGenerator<'a>,
    document_package: &str,
) -> Option<(Vec<swf::Tag<'a>>, TimelineClasses)> {
    let mut lowerer = Lowerer::new_with_timeline_generator(symbols, Some(generator))
        .with_document_package(document_package.to_string());
    let tags = lowerer.document_tags(document)?;
    Some((tags, lowerer.timeline_classes().to_vec()))
}

/// Like `lower_document_with_package`, with a timeline
/// generator; the document package name is derived from the
/// package (`XflPackage::document_package_name`). On success
/// returns the document tags plus generated timeline classes;
/// scripted documents gate exactly as
/// `lower_document_with_package` when the generator declines.
#[must_use]
pub fn lower_document_with_package_and_generator<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a flex_xfl::XflPackage,
    generator: TimelineGenerator<'a>,
) -> Option<(Vec<swf::Tag<'a>>, TimelineClasses)> {
    let resolver: FileResolver<'a> = Box::new(move |name: &str| package.read(name).ok());
    let mut lowerer = Lowerer::new_with_resolver(symbols, Some(resolver))
        .with_timeline_generator(generator)
        .with_document_package(package.document_package_name().to_string());
    let tags = lowerer.document_tags(document)?;
    Some((tags, lowerer.timeline_classes().to_vec()))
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
