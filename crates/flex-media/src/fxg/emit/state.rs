#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

use super::super::classify::FxgGate;
use super::super::tree::FxgNode;
use super::transform::Transform;
use super::{FxgBitmap, FxgGroup, FxgPiece, FxgPlacement, FxgSwfSprite, FxgTarget};

/// Per-sprite lowering state: shape ids, groups, definition order and gates.
pub(super) struct FxgCx {
    pub(super) shape_id: u16,
    pub(super) shapes: Vec<swf::Shape>,
    pub(super) groups: Vec<FxgGroup>,
    pub(super) bitmaps: Vec<FxgBitmap>,
    pub(super) order: Vec<FxgPiece>,
    pub(super) gates: Vec<FxgGate>,
    pub(super) images: Vec<(String, Vec<u8>)>,
    /// Graphics `version="1.0"` document (Java `FXGVersion.v1_0`
    /// branches in bitmap fill handling).
    pub(super) file_version_v1: bool,
}

impl FxgCx {
    pub(super) fn new(shape_id: u16, images: &[(String, Vec<u8>)]) -> Self {
        Self {
            shape_id,
            shapes: Vec::new(),
            groups: Vec::new(),
            bitmaps: Vec::new(),
            order: Vec::new(),
            gates: Vec::new(),
            images: images.to_vec(),
            file_version_v1: false,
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
        }
    }

    /// Decode the `BitmapFill` image of a leaf (`fill > BitmapFill`) and
    /// define it ahead of the leaf's shape. A leaf without a bitmap fill is
    /// `Ok(None)`; an unavailable or undecodable image is `Err(())` so the
    /// caller gates the leaf.
    pub(super) fn bitmap_slot(&mut self, node: &FxgNode) -> Result<Option<u16>, ()> {
        let Some(fill) = node.children.iter().find(|c| c.name == "fill") else {
            return Ok(None);
        };
        let Some(bitmap) = fill.children.iter().find(|c| c.name == "BitmapFill") else {
            return Ok(None);
        };
        let key = bitmap.attr("source").and_then(embed_key).ok_or(())?;
        self.define_bitmap(&key).map(Some)
    }

    /// Define the image `key` names (its PNG bytes from the unit's images)
    /// as the next bitmap piece; returns its slot.
    pub(super) fn define_bitmap(&mut self, key: &str) -> Result<u16, ()> {
        let bytes = self
            .images
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, bytes)| bytes.as_slice())
            .ok_or(())?;
        let asset = crate::image::transcode_png(bytes).map_err(|_| ())?;
        let index = self.bitmaps.len();
        self.bitmaps.push(FxgBitmap {
            width: asset.width,
            height: asset.height,
            data: crate::zlib::zlib_compress_best(&asset.argb),
        });
        self.order.push(FxgPiece::Bitmap(index));
        u16::try_from(index).map_err(|_| ())
    }
}

/// `@Embed('a.png')` (or `@Embed(source='a.png')`) → `a.png`.
pub(crate) fn embed_key(source: &str) -> Option<String> {
    let inner = source.trim().strip_prefix("@Embed(")?.strip_suffix(')')?;
    let inner = inner.rsplit_once('=').map_or(inner, |(_, value)| value);
    let key = inner.trim().trim_matches(['\'', '"']);
    (!key.is_empty()).then(|| key.to_string())
}

/// One container's display list: placements plus the next free depth.
#[derive(Default)]
pub(super) struct Stage {
    pub(super) placements: Vec<FxgPlacement>,
    pub(super) depth: u16,
}

impl Stage {
    pub(super) fn push(&mut self, target: FxgTarget, t: &Transform, alpha: f32) {
        self.push_cx(target, t, alpha, None);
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
    ) {
        self.push_full(target, t, alpha, color_transform, None, None, None);
    }

    /// Full placement: blend/clip/cache flags ride the same PO3 as the
    /// Java transcoder's `placeObject` (blend) and `mask` (clip depth,
    /// alpha-mask cache) writes.
    #[allow(
        clippy::too_many_arguments,
        reason = "placement fields mirror the PO3 flag set (depth, matrix, cxform, blend, clip, cache)"
    )]
    pub(super) fn push_full(
        &mut self,
        target: FxgTarget,
        t: &Transform,
        alpha: f32,
        color_transform: Option<swf::ColorTransform>,
        blend_mode: Option<swf::BlendMode>,
        clip_depth: Option<u16>,
        is_bitmap_cached: Option<bool>,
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
            blend_mode,
            clip_depth,
            is_bitmap_cached,
            target,
        });
    }
}
