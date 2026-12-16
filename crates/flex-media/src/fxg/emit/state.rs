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
    /// `FXG2SWFTranscoder.java:650-661`).
    pub(super) fn push_text(
        &mut self,
        target: FxgTarget,
        parent: &Transform,
        color_transform: Option<swf::ColorTransform>,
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
            target,
        });
    }
}
