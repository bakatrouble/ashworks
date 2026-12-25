//! Document entry points (`lower_document[_with_package]`) and
//! bitmap-instance lowering: sources resolve through the
//! lowerer's file resolver; the per-item compression choice
//! publishes `DefineBitsJpeg3` or `DefineBitsLossless2`. A
//! missing resolver/file gates as before. Paired byte
//! reproduction is NOT claimed.

use crate::xfl_bitmap_choice::BitmapChoice;
use crate::xfl_place::MAX_NESTING_DEPTH;
use crate::xfl_place::{Placement, compose, cxform, swf_matrix};
use crate::xfl_scripts::{TimelineClasses, TimelineGenerator, TimelinePrep, TimelineSlot};
use crate::xfl_sprite::{FileResolver, Lowerer};
use ash_xfl::{
    DomDocument, ElementKind, Layer, Matrix2d, MediaItem, MediaKind, SymbolItem, SymbolType,
    Timeline, TimelineElement,
};
use std::collections::HashMap;

impl<'a> Lowerer<'a> {
    /// Supply per-item bitmap choices from `MediaItem`s (keyed
    /// by name and href); `document_tags` adds its own media
    /// without overriding keys set here.
    #[must_use]
    pub fn with_bitmap_media(mut self, media: &[MediaItem]) -> Self {
        for item in media {
            BitmapChoice::register(
                &mut self.bitmap_media,
                &mut self.bitmap_hrefs,
                item,
                true,
                80,
            );
        }
        self
    }

    /// Lower the document's main timeline through this
    /// lowerer's configuration (scripted timelines invoke the
    /// generator once when configured, else gate as before).
    /// Consumes accumulated `defs`.
    pub fn document_tags(&mut self, document: &'a DomDocument) -> Option<Vec<swf::Tag<'a>>> {
        self.publish_gate(document)?;
        // Register the document's own bitmap media choices
        // (explicit `with_bitmap_media` keys win); the publish
        // profile's JPEG quality is the per-item default.
        let default_quality = self.publish_default_quality();
        for item in &document.media {
            BitmapChoice::register(
                &mut self.bitmap_media,
                &mut self.bitmap_hrefs,
                item,
                false,
                default_quality,
            );
        }
        self.register_sound_media(&document.media);
        self.frame_rate = document.stage.frame_rate;
        if document.timelines.is_empty() {
            return None;
        }
        let (pending_class, externally_owned) = match self.prepare_document_class(document) {
            TimelinePrep::Scriptless => (None, false),
            TimelinePrep::Ready(class_name, abc) => (Some((class_name, abc)), false),
            TimelinePrep::ExternallyOwned => (None, true),
            TimelinePrep::Gated => return None,
        };
        let allow_scripts = pending_class.is_some() || externally_owned;
        let mut tags = self.append_document_scenes(document, allow_scripts)?;
        if let Some((class_name, abc)) = pending_class {
            self.record_timeline_class(class_name, 0, abc);
        }
        // Exported linkage library defines + bindings (Flash
        // publish defines the whole library, placed or not).
        self.lower_linkage_symbols()?;
        self.lower_linkage_media(document)?;
        let wrappers = self.dead_graphic_wrappers();
        let mut out = std::mem::take(&mut self.defs);
        out.append(&mut tags);
        self.prune_dead_graphic_wrappers(&mut out, &wrappers);
        Some(out)
    }
}

impl Lowerer<'_> {
    /// Force-allocate chars for exported linkage media (sounds,
    /// bitmaps) in authored order and record their bindings.
    /// `None` gates like placement (missing/unsupported bytes).
    pub(crate) fn lower_linkage_media(&mut self, document: &DomDocument) -> Option<()> {
        for item in &document.media {
            let Some(class_name) = crate::xfl_registration::media_linkage_class(item) else {
                continue;
            };
            let name = item.name.as_ref()?;
            let id = match item.kind {
                MediaKind::Sound => self.sound_char(name)?.0,
                MediaKind::Bitmap => self.bitmap_char(name)?,
                MediaKind::Unknown(_) => continue,
            };
            self.record_linkage_binding(class_name, id);
        }
        Some(())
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
    package: &'a ash_xfl::XflPackage,
) -> Option<Vec<swf::Tag<'a>>> {
    let resolver: FileResolver<'a> = Box::new(move |name: &str| package.read(name).ok());
    let lowerer = Lowerer::new_with_resolver(symbols, Some(resolver));
    let mut lowerer = crate::xfl_publish::apply_package_publish_settings(lowerer, package)?;
    lowerer.document_tags(document)
}

/// Like `lower_document`, with a timeline generator and an
/// explicitly supplied document package name (`<pkg>_fla`).
/// Scripted documents gate as `lower_document` on decline.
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
/// generator; package name from the package. Scripted
/// documents gate as the resolver-only path on decline.
#[must_use]
pub fn lower_document_with_package_and_generator<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a ash_xfl::XflPackage,
    generator: TimelineGenerator<'a>,
) -> Option<(Vec<swf::Tag<'a>>, TimelineClasses)> {
    let resolver: FileResolver<'a> = Box::new(move |name: &str| package.read(name).ok());
    let lowerer = Lowerer::new_with_resolver(symbols, Some(resolver))
        .with_timeline_generator(generator)
        .with_document_package(package.document_package_name().to_string());
    let mut lowerer = crate::xfl_publish::apply_package_publish_settings(lowerer, package)?;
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
            && choice.imported_jpeg
        {
            // Imported JPEG bytes publish verbatim.
            let asset = ash_media::image::transcode_jpeg(&bytes).ok()?;
            if let Some(id) = self.imported_jpeg_ids.get(&asset.data) {
                return Some(*id);
            }
            let id = self.alloc()?;
            self.imported_jpeg_ids.insert(asset.data.clone(), id);
            let data: &'a [u8] = Box::leak(asset.data.into_boxed_slice());
            self.defs.push(swf::Tag::DefineBitsJpeg2 {
                id,
                jpeg_data: data,
            });
            return Some(id);
        }
        if let Some(choice) = self.bitmap_media.get(source).copied()
            && choice.jpeg
        {
            let asset = ash_media::image::transcode_jpeg3(&bytes, choice.quality).ok()?;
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
        let asset = ash_media::image::transcode_png(&bytes).ok()?;
        let zlib = ash_media::zlib::zlib_compress_best(&asset.argb);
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
    #[expect(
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
                ratio: None,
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
            lowerer: &Lowerer<'_>,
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
        element: &TimelineElement,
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
    fn slot_type_qname(&self, element: &TimelineElement) -> String {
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
