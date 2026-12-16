//! Document entry points (`lower_document[_with_package]`) and
//! bitmap-instance lowering: sources resolve through the
//! lowerer's file resolver; the per-item compression choice
//! publishes `DefineBitsJpeg3` or `DefineBitsLossless2`. A
//! missing resolver/file gates as before. Paired byte
//! reproduction is NOT claimed.

use crate::xfl_place::MAX_NESTING_DEPTH;
use crate::xfl_place::{Placement, compose, cxform, swf_matrix};
use crate::xfl_scripts::{TimelineClasses, TimelineGenerator, TimelinePrep, TimelineSlot};
use crate::xfl_sprite::{FileResolver, Lowerer};
use flex_xfl::{
    DomDocument, ElementKind, Layer, Matrix2d, MediaItem, MediaKind, SymbolItem, SymbolType,
    Timeline, TimelineElement,
};
use std::collections::HashMap;

/// Per-item bitmap encoding choice from a `MediaItem`'s
/// compression attrs (`compressionType`, else
/// `originalCompressionType`, + `quality`): jpeg iff the type
/// indicates jpeg/jpg, else lossless (absent = default).
/// Quality rounded+clamped 0..=100, default 80.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BitmapChoice {
    pub jpeg: bool,
    pub quality: u8,
}

impl BitmapChoice {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "quality rounded and clamped to 0..=100 before cast"
    )]
    fn from_media(item: &MediaItem) -> Self {
        let jpeg = item
            .compression_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("jpeg") || t.eq_ignore_ascii_case("jpg"));
        let quality = item.quality.map_or(80, |q| {
            // `as u8` saturates on overflow and maps NaN to 0;
            // clamp first for the normal range.
            q.round().clamp(0.0, 100.0) as u8
        });
        Self { jpeg, quality }
    }

    fn register(
        map: &mut HashMap<String, BitmapChoice>,
        hrefs: &mut HashMap<String, String>,
        item: &MediaItem,
        overwrite: bool,
    ) {
        if item.kind != MediaKind::Bitmap {
            return;
        }
        let choice = Self::from_media(item);
        for key in [item.name.as_deref(), item.href.as_deref()]
            .into_iter()
            .flatten()
        {
            if overwrite {
                map.insert(key.to_string(), choice);
            } else {
                map.entry(key.to_string()).or_insert(choice);
            }
        }
        // Name-form references resolve their file through href.
        if let (Some(name), Some(href)) = (item.name.as_deref(), item.href.as_deref()) {
            if overwrite {
                hrefs.insert(name.to_string(), href.to_string());
            } else {
                hrefs
                    .entry(name.to_string())
                    .or_insert_with(|| href.to_string());
            }
        }
    }
}

impl<'a> Lowerer<'a> {
    /// Supply per-item bitmap encoding choices from parsed
    /// `MediaItem`s (keyed by item name and href); combinable
    /// with `new_with_resolver` for symbol-only lowering.
    /// `document_tags` additionally registers the document's own
    /// media (without overriding keys set here).
    #[must_use]
    pub fn with_bitmap_media(mut self, media: &[MediaItem]) -> Self {
        for item in media {
            BitmapChoice::register(&mut self.bitmap_media, &mut self.bitmap_hrefs, item, true);
        }
        self
    }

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
        // Register the document's own bitmap media choices
        // (explicit `with_bitmap_media` keys win).
        for item in &document.media {
            BitmapChoice::register(&mut self.bitmap_media, &mut self.bitmap_hrefs, item, false);
        }
        self.register_sound_media(&document.media);
        self.frame_rate = document.stage.frame_rate;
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
        // Name-form references read through the item's href;
        // href-form and unregistered sources read verbatim.
        let file_source = self.bitmap_hrefs.get(source).map_or(source, String::as_str);
        let bytes = self.file_resolver.as_ref()?(file_source)?;
        if let Some(choice) = self.bitmap_media.get(source).copied()
            && choice.jpeg
        {
            let asset = crate::image::transcode_jpeg3(&bytes, choice.quality).ok()?;
            let key = (
                asset.width,
                asset.height,
                asset.jpeg_data.clone(),
                asset.alpha_data.clone(),
            );
            if let Some(id) = self.jpeg_ids.get(&key) {
                return Some(*id);
            }
            let id = self.alloc()?;
            self.jpeg_ids.insert(key, id);
            let data: &'a [u8] = Box::leak(asset.jpeg_data.into_boxed_slice());
            let alpha_data: &'a [u8] = Box::leak(asset.alpha_data.into_boxed_slice());
            self.defs
                .push(swf::Tag::DefineBitsJpeg3(swf::DefineBitsJpeg3 {
                    id,
                    version: 3,
                    deblocking: swf::Fixed8::ZERO,
                    data,
                    alpha_data,
                }));
            return Some(id);
        }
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
    /// char + composed matrix/cxform/name/filters/blend/cache; no clip.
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
        blend_mode: Option<swf::BlendMode>,
        is_bitmap_cached: Option<bool>,
    ) -> Option<()> {
        let reference = element
            .bitmap_item_ref
            .as_deref()
            .or(element.library_item_ref.as_deref())?;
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
                blend_mode,
                is_bitmap_cached,
            },
        );
        Some(())
    }

    /// Typed stage instance slots of a timeline, in document
    /// order (layers depth-first incl. folder children, frames
    /// in order, elements depth-first through group members),
    /// deduped by name with first occurrence winning. Nesting
    /// beyond the cap truncates.
    ///
    /// Type derivation (`type_qname`, empty = underivable):
    /// - `SymbolInstance` resolving to a known symbol: its
    ///   `linkageClassName` when set, else `flash.display.MovieClip`
    ///   for Graphic/MovieClip symbols (an absent `symbolType` attr and no
    ///   linkage use that default); Button/
    ///   Component/Unknown and unresolved refs stay untyped.
    /// - `Text`: dynamic → `flash.text.TextField`, static →
    ///   `flash.display.MovieClip` (canonical AS3 types).
    /// - Everything else (bitmap/shape/group/primitive named
    ///   elements): untyped — no paired evidence.
    pub(crate) fn document_instance_slots(&self, timeline: &Timeline) -> Vec<TimelineSlot> {
        fn walk_layer(
            lowerer: &crate::xfl_sprite::Lowerer<'_>,
            layer: &Layer,
            out: &mut Vec<TimelineSlot>,
            nesting: usize,
        ) {
            if nesting > MAX_NESTING_DEPTH {
                return;
            }
            for frame in &layer.frames {
                for element in &frame.elements {
                    lowerer.walk_slot_element(element, out, 0);
                }
            }
            for child in &layer.children {
                walk_layer(lowerer, child, out, nesting + 1);
            }
        }
        let mut out = Vec::new();
        for layer in &timeline.layers {
            walk_layer(self, layer, &mut out, 0);
        }
        out
    }

    fn walk_slot_element(
        &self,
        element: &flex_xfl::TimelineElement,
        out: &mut Vec<TimelineSlot>,
        nesting: usize,
    ) {
        if nesting > MAX_NESTING_DEPTH {
            return;
        }
        if let Some(name) = element.name.as_deref()
            && !name.is_empty()
            && !out.iter().any(|seen| seen.name == name)
        {
            out.push(TimelineSlot {
                name: name.to_string(),
                type_qname: self.slot_type_qname(element),
            });
        }
        for member in &element.members {
            self.walk_slot_element(member, out, nesting + 1);
        }
    }

    /// Derived type qname for one named stage element (see
    /// `document_instance_slots` for the rules).
    fn slot_type_qname(&self, element: &flex_xfl::TimelineElement) -> String {
        match element.kind {
            ElementKind::SymbolInstance => {
                let Some(reference) = element.library_item_ref.as_deref() else {
                    return String::new();
                };
                let Some(symbol) = self.symbols.get(reference).copied() else {
                    return String::new();
                };
                if let Some(linkage) = symbol
                    .linkage_attrs
                    .get("linkageClassName")
                    .filter(|name| !name.is_empty())
                {
                    return linkage.clone();
                }
                match symbol.symbol_type {
                    SymbolType::Graphic | SymbolType::MovieClip => {
                        "flash.display.MovieClip".to_string()
                    }
                    SymbolType::Button | SymbolType::Component | SymbolType::Unknown(_) => {
                        String::new()
                    }
                }
            }
            ElementKind::Text => {
                let dynamic = element.text.as_ref().is_some_and(|text| text.dynamic);
                if dynamic {
                    "flash.text.TextField".to_string()
                } else {
                    "flash.display.MovieClip".to_string()
                }
            }
            _ => String::new(),
        }
    }
}
