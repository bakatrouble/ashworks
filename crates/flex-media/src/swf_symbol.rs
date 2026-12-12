//! SWF symbol extraction: `MovieTranscoder.extractDefineTag` port.
//!
//! Java map: `MovieTranscoder.extractDefineTag(results, assetSource,
//! symbolName, args)` looks the symbol up in the source SWF's export
//! dictionary (`Dictionary.getTag`) and uses the `DefineTag` (usually a
//! `DefineSprite`) as the asset's `defineTag`; the frame export walk then
//! defines the tag plus its reference closure (`frame.getReferences()`).
//!
//! This port does the same closure copy explicitly:
//!
//! 1. Parse the source SWF (`Assets.swf` in practice) and resolve `symbol`
//!    through its `ExportAssets` table (the dictionary key Java uses).
//! 2. Walk the reference closure: `DefineSprite` → placed character ids,
//!    `DefineShape` → bitmap-fill character ids (cursor art and the
//!    `__brokenImage` bitmap skin are the corpus cases).
//! 3. Emit the closure sorted by **source character id ascending**,
//!    renumbered from `id_base`. This matches the reference define walk
//!    byte-for-byte: the blessed cursor blocks are verbatim `Assets.swf`
//!    art (same shape bounds/fills/records, same `PlaceObject` matrices,
//!    only ids remapped; verified in `link.rs::blessed_asset_block_parity`).
//!
//! Unsupported closure members (`DefineButton`, morph shapes, fonts inside
//! a symbol) are an explicit error — none occur in the SDK fixtures.

use std::collections::{BTreeSet, HashMap};

/// One extracted symbol: closure tags ready to emit plus the export name.
#[derive(Debug)]
pub struct ExtractedSymbol<'a> {
    /// Closure tags in source-id ascending order (reference define order).
    pub tags: Vec<swf::Tag<'a>>,
    /// New character id of the exported top tag (`tags` is non-empty, so
    /// this is the id of the last tag).
    pub top_id: u16,
    /// Export name as stored in the source SWF (`ExportAssets` entry).
    pub export_name: String,
    /// Source character id of the exported top tag (for diagnostics).
    pub source_id: u16,
}

/// Owned, decompressed source SWF for symbol extraction.
///
/// `Movie` borrows the decompressed tag stream, so the bytes must outlive
/// every extracted tag — the linker keeps one of these per `SwfSymbol`
/// asset in its prepared (owned) buffers and extracts during emission.
pub struct SymbolSource {
    buf: swf::SwfBuf,
}

impl SymbolSource {
    /// Decompress `swf_bytes` (e.g. `Assets.swf`) for later extraction.
    pub fn load(swf_bytes: &[u8]) -> Result<Self, String> {
        let buf = swf::decompress_swf(swf_bytes).map_err(|e| format!("decompress: {e:?}"))?;
        Ok(Self { buf })
    }
}

/// Extract `symbol` from a loaded source SWF, renumbering the closure from
/// `id_base`.
///
/// Tags borrow `source`; `source` must outlive the result.
pub fn extract_symbol_tags<'a>(
    source: &'a SymbolSource,
    symbol: &str,
    id_base: u16,
) -> Result<ExtractedSymbol<'a>, String> {
    let movie = swf::parse_swf(&source.buf).map_err(|e| format!("parse: {e:?}"))?;
    let source_id = find_export_id(&movie.tags, symbol)?;
    let index = DefineIndex::collect(&movie.tags);
    let needed = walk_closure(source_id, &index)?;
    emit_closure(&index, &needed, id_base, symbol, source_id)
}

/// Export dictionary scan (Java `Dictionary.getTag`): first ExportAssets hit.
fn find_export_id(tags: &[swf::Tag<'_>], symbol: &str) -> Result<u16, String> {
    let mut source_id = None;
    for tag in tags {
        if let swf::Tag::ExportAssets(exports) = tag {
            for asset in exports {
                if asset.name.as_bytes() == symbol.as_bytes() && source_id.is_none() {
                    source_id = Some(asset.id);
                }
            }
        }
    }
    source_id.ok_or_else(|| format!("missing symbol: {symbol}"))
}

/// Define tags by character id (the dictionary `extractDefineTag` walks).
struct DefineIndex<'x, 'a> {
    shapes: HashMap<u16, &'x swf::Shape>,
    sprites: HashMap<u16, &'x swf::Sprite<'a>>,
    jpeg: HashMap<u16, &'a [u8]>,
    lossless: HashMap<u16, &'x swf::DefineBitsLossless<&'a [u8]>>,
}

impl<'x, 'a> DefineIndex<'x, 'a> {
    fn collect(tags: &'x [swf::Tag<'a>]) -> Self {
        let mut shapes: HashMap<u16, &'x swf::Shape> = HashMap::new();
        let mut sprites: HashMap<u16, &'x swf::Sprite<'a>> = HashMap::new();
        let mut jpeg: HashMap<u16, &'a [u8]> = HashMap::new();
        let mut lossless: HashMap<u16, &'x swf::DefineBitsLossless<&'a [u8]>> = HashMap::new();
        for tag in tags {
            match tag {
                swf::Tag::DefineShape(shape) => {
                    shapes.insert(shape.id, shape);
                }
                swf::Tag::DefineSprite(sprite) => {
                    sprites.insert(sprite.id, sprite);
                }
                swf::Tag::DefineBitsJpeg2 { id, jpeg_data } => {
                    jpeg.insert(*id, jpeg_data);
                }
                swf::Tag::DefineBitsLossless(bits) => {
                    lossless.insert(bits.id, bits);
                }
                _ => {}
            }
        }
        Self {
            shapes,
            sprites,
            jpeg,
            lossless,
        }
    }
}

/// Closure walk (Java `Tag.getReferences` over the sprite tree): every
/// character id reachable from `source_id` through sprite placements and
/// shape bitmap fills.
fn walk_closure(source_id: u16, index: &DefineIndex<'_, '_>) -> Result<BTreeSet<u16>, String> {
    let mut needed: BTreeSet<u16> = BTreeSet::new();
    let mut stack = vec![source_id];
    while let Some(id) = stack.pop() {
        if !needed.insert(id) {
            continue;
        }
        if let Some(sprite) = index.sprites.get(&id) {
            for inner in &sprite.tags {
                match inner {
                    swf::Tag::PlaceObject(place) => match place.action {
                        swf::PlaceObjectAction::Place(cid)
                        | swf::PlaceObjectAction::Replace(cid) => stack.push(cid),
                        swf::PlaceObjectAction::Modify | swf::PlaceObjectAction::None => {}
                    },
                    // Structural sprite tags carry no references and ride
                    // through extraction verbatim (Java `getReferences`
                    // only follows placements).
                    swf::Tag::ShowFrame | swf::Tag::End => {}
                    _ => {
                        return Err(format!("unsupported tag inside sprite {id}"));
                    }
                }
            }
        } else if let Some(shape) = index.shapes.get(&id) {
            for fill in shape_fill_ids(shape) {
                stack.push(fill);
            }
        } else if index.jpeg.contains_key(&id) || index.lossless.contains_key(&id) {
            // Leaf raster payload.
        } else {
            return Err(format!(
                "symbol closure references tag {id} of unsupported kind"
            ));
        }
    }
    Ok(needed)
}

/// Renumber the closure in source-id ascending order (reference define
/// order) from `id_base` and copy the tags.
fn emit_closure<'a>(
    index: &DefineIndex<'_, 'a>,
    needed: &BTreeSet<u16>,
    id_base: u16,
    symbol: &str,
    source_id: u16,
) -> Result<ExtractedSymbol<'a>, String> {
    let mut remap: HashMap<u16, u16> = HashMap::new();
    let mut next = id_base;
    for old in needed {
        remap.insert(*old, next);
        next = next
            .checked_add(1)
            .ok_or_else(|| "character id overflow".to_string())?;
    }

    let mut tags = Vec::with_capacity(needed.len());
    for old in needed {
        let new = remap[old];
        if let Some(shape) = index.shapes.get(old) {
            let mut renumbered = (*shape).clone();
            renumbered.id = new;
            remap_shape_fills(&mut renumbered, &remap)?;
            tags.push(swf::Tag::DefineShape(Box::new(renumbered)));
        } else if let Some(sprite) = index.sprites.get(old) {
            tags.push(swf::Tag::DefineSprite(remap_sprite(sprite, &remap, new)?));
        } else if let Some(data) = index.jpeg.get(old) {
            tags.push(swf::Tag::DefineBitsJpeg2 {
                id: new,
                jpeg_data: data,
            });
        } else if let Some(bits) = index.lossless.get(old) {
            tags.push(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                version: bits.version,
                id: new,
                format: bits.format,
                width: bits.width,
                height: bits.height,
                data: bits.data,
            }));
        }
    }

    let top_id = remap[&source_id];
    Ok(ExtractedSymbol {
        tags,
        top_id,
        export_name: symbol.to_string(),
        source_id,
    })
}

/// Copy one sprite with its placements renumbered through `remap`.
fn remap_sprite<'a>(
    sprite: &swf::Sprite<'a>,
    remap: &HashMap<u16, u16>,
    new: u16,
) -> Result<swf::Sprite<'a>, String> {
    let mut inner = Vec::with_capacity(sprite.tags.len());
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(place) => {
                let action = match place.action {
                    swf::PlaceObjectAction::Place(cid) => {
                        swf::PlaceObjectAction::Place(remap_id(remap, cid)?)
                    }
                    swf::PlaceObjectAction::Replace(cid) => {
                        swf::PlaceObjectAction::Replace(remap_id(remap, cid)?)
                    }
                    swf::PlaceObjectAction::Modify => swf::PlaceObjectAction::Modify,
                    swf::PlaceObjectAction::None => swf::PlaceObjectAction::None,
                };
                inner.push(swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
                    version: place.version,
                    action,
                    depth: place.depth,
                    matrix: place.matrix,
                    color_transform: place.color_transform,
                    ratio: place.ratio,
                    name: place.name,
                    clip_depth: place.clip_depth,
                    class_name: place.class_name,
                    filters: place.filters.clone(),
                    background_color: place.background_color,
                    blend_mode: place.blend_mode,
                    clip_actions: place.clip_actions.clone(),
                    has_image: place.has_image,
                    is_bitmap_cached: place.is_bitmap_cached,
                    is_visible: place.is_visible,
                    amf_data: place.amf_data,
                })));
            }
            // Structural tags copy through verbatim, like Java's
            // `extractDefineTag` sprite rebuild.
            swf::Tag::ShowFrame | swf::Tag::End => {
                inner.push(match tag {
                    swf::Tag::ShowFrame => swf::Tag::ShowFrame,
                    _ => swf::Tag::End,
                });
            }
            _ => return Err(format!("unsupported tag inside sprite {}", sprite.id)),
        }
    }
    Ok(swf::Sprite {
        id: new,
        num_frames: sprite.num_frames,
        tags: inner,
    })
}

/// Java `TagEncoder` writes placement matrices with scale fields
/// always present (1.0 scales at 18 bits) and `nTranslateBits` floored
/// at 1, while ruffle's writer elides identity scale and zero
/// translate. Nudge by one ulp / one twip so encoded sizes match the
/// reference (same trick as `svg::emit::usvg_to_swf_matrix`).
///
/// Measurement only: the nudged values differ from the reference
/// (a = 1.0 exactly, tx = 0, presence flags set), so production
/// remapping must not apply this — it broke normalized sprite
/// payload parity in the css/spark cases. The faithful fix is a
/// writer seam that preserves hasScale/nTranslateBits presence
/// (ruffle infers both from values); until then this serves the
/// flex-linker test helper's symmetric size comparison.
#[must_use]
pub fn java_place_matrix(mut m: swf::Matrix) -> swf::Matrix {
    if m.a == swf::Fixed16::ONE && m.d == swf::Fixed16::ONE {
        m.a = swf::Fixed16::from_f32(1.0 + 1.0 / 65536.0);
    }
    if m.tx == swf::Twips::ZERO && m.ty == swf::Twips::ZERO {
        m.tx = swf::Twips::new(-1);
    }
    m
}

fn remap_id(remap: &HashMap<u16, u16>, old: u16) -> Result<u16, String> {
    remap
        .get(&old)
        .copied()
        .ok_or_else(|| format!("closure id {old} has no new id"))
}

/// Bitmap-fill character ids referenced by a shape (both the base styles
/// and per-record `new_styles`, like the linker emit pass).
fn shape_fill_ids(shape: &swf::Shape) -> Vec<u16> {
    let mut ids = Vec::new();
    let mut push = |style: &swf::FillStyle| {
        if let swf::FillStyle::Bitmap { id, .. } = style {
            ids.push(*id);
        }
    };
    for style in &shape.styles.fill_styles {
        push(style);
    }
    for record in &shape.shape {
        if let swf::ShapeRecord::StyleChange(change) = record
            && let Some(styles) = &change.new_styles
        {
            for style in &styles.fill_styles {
                push(style);
            }
        }
    }
    ids
}

fn remap_shape_fills(shape: &mut swf::Shape, remap: &HashMap<u16, u16>) -> Result<(), String> {
    let fix = |style: &mut swf::FillStyle| -> Result<(), String> {
        if let swf::FillStyle::Bitmap { id, .. } = style {
            *id = remap_id(remap, *id)?;
        }
        Ok(())
    };
    for style in &mut shape.styles.fill_styles {
        fix(style)?;
    }
    for record in &mut shape.shape {
        if let swf::ShapeRecord::StyleChange(change) = record
            && let Some(styles) = &mut change.new_styles
        {
            for style in &mut styles.fill_styles {
                fix(style)?;
            }
        }
    }
    Ok(())
}
