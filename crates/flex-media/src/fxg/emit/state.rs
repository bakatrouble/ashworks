#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

use super::super::classify::FxgGate;
use super::super::tree::FxgNode;
use super::transform::Transform;
use super::{FxgBitmap, FxgGroup, FxgPiece, FxgPlacement, FxgSwfSprite, FxgTarget};

/// One defined bitmap image: its slot index in the owning sprite's
/// `bitmaps`, pixel size, and whether this call defined it (the
/// caller emits the `DefineBitsLossless2` piece at the Java position).
#[derive(Debug, Clone, Copy)]
pub(super) struct BitmapSlot {
    pub(super) index: u16,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) created: bool,
}

/// Per-sprite lowering state: shape ids, groups, definition order and gates.
pub(super) struct FxgCx {
    pub(super) shape_id: u16,
    pub(super) shapes: Vec<swf::Shape>,
    pub(super) groups: Vec<FxgGroup>,
    pub(super) bitmaps: Vec<FxgBitmap>,
    /// Source key of each bitmap in `bitmaps` (parallel vec): the same
    /// source defined twice emits one image (Java defines one
    /// `DefineBits` per source).
    pub(super) bitmap_keys: Vec<String>,
    pub(super) order: Vec<FxgPiece>,
    pub(super) gates: Vec<FxgGate>,
    pub(super) images: Vec<(String, Vec<u8>)>,
    /// Graphics `version="1.0"` document (Java `FXGVersion.v1_0`
    /// branches in bitmap fill handling).
    pub(super) file_version_v1: bool,
    /// Inside mask content (Java `isPartofClipMask`): bitmap
    /// leaves degrade to solid rects, clip paths disable.
    pub(super) in_mask: bool,
    /// The current node's filters were hoisted to a masked
    /// group's `MaskFilter` sprite; suppress direct carry.
    pub(super) suppress_filters: bool,
}

impl FxgCx {
    pub(super) fn new(shape_id: u16, images: &[(String, Vec<u8>)]) -> Self {
        Self {
            shape_id,
            shapes: Vec::new(),
            groups: Vec::new(),
            bitmaps: Vec::new(),
            bitmap_keys: Vec::new(),
            order: Vec::new(),
            gates: Vec::new(),
            images: images.to_vec(),
            file_version_v1: false,
            in_mask: false,
            suppress_filters: false,
        }
    }

    pub(super) fn finish(self, placements: Vec<FxgPlacement>) -> FxgSwfSprite {
        FxgSwfSprite {
            shapes: self.shapes,
            groups: self.groups,
            bitmaps: self.bitmaps,
            order: self.order,
            placements,
            gates: self.gates,
            scaling_grid: None,
        }
    }

    /// Decode the `BitmapFill` image of a leaf (`fill > BitmapFill`) and
    /// define it (once per source). A leaf without a bitmap fill is
    /// `Ok(None)`; an unavailable or undecodable image is `Err(())` so the
    /// caller gates the leaf. The `DefineBitsLossless2` piece itself is
    /// emitted by the caller at the Java position (after the clip sprite
    /// on the clip path, before the shape otherwise).
    pub(super) fn bitmap_slot(&mut self, node: &FxgNode) -> Result<Option<BitmapSlot>, ()> {
        let Some(fill) = node.children.iter().find(|c| c.name == "fill") else {
            return Ok(None);
        };
        let Some(bitmap) = fill.children.iter().find(|c| c.name == "BitmapFill") else {
            return Ok(None);
        };
        let key = bitmap.attr("source").and_then(source_key).ok_or(())?;
        self.define_bitmap(&key).map(Some)
    }

    /// Define the image `key` names (its PNG bytes from the unit's images);
    /// a source already defined reuses its slot. Does not emit the piece.
    pub(super) fn define_bitmap(&mut self, key: &str) -> Result<BitmapSlot, ()> {
        if let Some(index) = self.bitmap_keys.iter().position(|k| k == key) {
            let bitmap = &self.bitmaps[index];
            return Ok(BitmapSlot {
                index: u16::try_from(index).map_err(|_| ())?,
                width: u32::from(bitmap.width),
                height: u32::from(bitmap.height),
                created: false,
            });
        }
        let bytes = self
            .images
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, bytes)| bytes.as_slice())
            .ok_or(())?;
        let asset = crate::image::transcode_png(bytes).map_err(|_| ())?;
        let slot = BitmapSlot {
            index: u16::try_from(self.bitmaps.len()).map_err(|_| ())?,
            width: u32::from(asset.width),
            height: u32::from(asset.height),
            created: true,
        };
        self.bitmap_keys.push(key.to_string());
        self.bitmaps.push(FxgBitmap {
            width: asset.width,
            height: asset.height,
            data: crate::zlib::zlib_compress_best(&asset.argb),
        });
        Ok(slot)
    }

    /// Drop a just-defined bitmap again (invisible image elements
    /// resolve their source like Java's `createDefineBits` but the
    /// tag is never emitted). A reused slot stays.
    pub(super) fn undefine_bitmap(&mut self, slot: &BitmapSlot) {
        if slot.created && self.bitmaps.len() == usize::from(slot.index) + 1 {
            self.bitmaps.pop();
            self.bitmap_keys.pop();
        }
    }

    /// Emit the `DefineBitsLossless2` piece for a newly defined bitmap.
    pub(super) fn note_bitmap(&mut self, slot: &BitmapSlot) {
        if slot.created {
            self.order.push(FxgPiece::Bitmap(usize::from(slot.index)));
        }
    }
}

/// Java `parseSource` (`FXG2SWFTranscoder.java:1494-1518`): trim;
/// `@Embed('a.png')` (or `@Embed(source='a.png')`) unwraps to the
/// inner path, any other value is the raw relative path itself.
pub(crate) fn source_key(source: &str) -> Option<String> {
    let trimmed = source.trim();
    if let Some(inner) = trimmed
        .strip_prefix("@Embed(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let inner = inner.rsplit_once('=').map_or(inner, |(_, value)| value);
        let key = inner.trim().trim_matches(['\'', '"']);
        return (!key.is_empty()).then(|| key.to_string());
    }
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// One container's display list: placements plus the next free depth.
#[derive(Default)]
pub(super) struct Stage {
    pub(super) placements: Vec<FxgPlacement>,
    pub(super) depth: u16,
}

impl Stage {
    pub(super) fn push(
        &mut self,
        target: FxgTarget,
        t: &Transform,
        alpha: f32,
        filters: Option<Vec<swf::Filter>>,
    ) {
        self.push_cx(target, t, alpha, None, filters);
    }

    /// Push with an explicit placement color transform (leaf
    /// `<colorTransform>` / `alpha`); the alpha field stays unset so
    /// the linker does not double-apply the tint.
    pub(super) fn push_cx(
        &mut self,
        target: FxgTarget,
        t: &Transform,
        alpha: f32,
        color_transform: Option<swf::ColorTransform>,
        filters: Option<Vec<swf::Filter>>,
    ) {
        self.depth += 1;
        self.placements.push(FxgPlacement {
            depth: self.depth,
            matrix: if t.is_identity() {
                swf::Matrix::default()
            } else {
                t.matrix()
            },
            alpha: match color_transform {
                Some(_) => None,
                None => (alpha < 1.0).then_some(alpha),
            },
            color_transform,
            // Shape/group placements resolve AUTO to NORMAL
            // (`FXG2SWFTranscoder.java:358-359,428-431`). Stock `swf`
            // writes `Normal` as byte 0; bytes 0 and 1 both decode as
            // normal (`BlendMode.java:26-45`), so the spelling carries
            // no behavioral difference.
            blend_mode: Some(swf::BlendMode::Normal),
            filters,
            clip_depth: None,
            target,
        });
    }

    /// Push with an explicit matrix and blend mode (the `BitmapFill`
    /// image sprite rides a fresh graphic context in Java: identity
    /// matrix, no blend byte, no tint).
    pub(super) fn push_placed(
        &mut self,
        target: FxgTarget,
        matrix: swf::Matrix,
        blend_mode: Option<swf::BlendMode>,
        filters: Option<Vec<swf::Filter>>,
    ) {
        self.depth += 1;
        self.placements.push(FxgPlacement {
            depth: self.depth,
            matrix,
            alpha: None,
            color_transform: None,
            blend_mode,
            filters,
            clip_depth: None,
            target,
        });
    }

    /// Push a text-element placement (`TextGraphic`/`RichText`):
    /// the Flex graphic context drops the node's own transform,
    /// blend mode and alpha (`FlexTextGraphicNode.java:100-136`,
    /// `FlexRichTextNode.java:78-94`), so the placement carries the
    /// parent transform only, no blend mode, and only an explicit
    /// `<colorTransform>` child as its tint. `blend_mode: None`
    /// encodes no blend byte (`FXG2SWFTranscoder.placeObject`
    /// emits one only when `context.blendMode != null`,
    /// `FXG2SWFTranscoder.java:650-661`). Filters ride the
    /// placement like any graphic-content placement
    /// (`GraphicContentNode.createGraphicContext` copies the
    /// node's filter list; reference-probed on RichText).
    pub(super) fn push_text(
        &mut self,
        target: FxgTarget,
        parent: &Transform,
        color_transform: Option<swf::ColorTransform>,
        filters: Option<Vec<swf::Filter>>,
    ) {
        self.depth += 1;
        self.placements.push(FxgPlacement {
            depth: self.depth,
            matrix: if parent.is_identity() {
                swf::Matrix::default()
            } else {
                parent.matrix()
            },
            alpha: None,
            color_transform,
            blend_mode: None,
            filters,
            clip_depth: None,
            target,
        });
    }
}
