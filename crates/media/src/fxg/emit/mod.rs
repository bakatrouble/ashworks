#![expect(
    clippy::cast_possible_truncation,
    reason = "SWF twips from user-space units; canvas-bounded so the i32 cast cannot overflow"
)]

mod image;
mod instmask;
mod leaf;
mod mask;
mod node;
pub(crate) mod state;
mod transform;

use super::classify::FxgGate;
use super::tree::{FxgNode, parse_fxg_tree};
use std::collections::HashMap;

use node::emit_node;
use state::{FxgCx, Stage};
pub(crate) use transform::Transform;

// ---------------------------------------------------------------------------
// Emission: FXG → DefineShape bodies + placements + definition sprites
// ---------------------------------------------------------------------------

/// Placement of one piece (shape or group sprite) inside a sprite.
#[derive(Debug, Clone)]
pub struct FxgPlacement {
    pub depth: u16,
    pub matrix: swf::Matrix,
    /// Alpha-only placement tint (`alpha < 1.0`); superseded by
    /// `color_transform` when the node carries a full transform.
    pub alpha: Option<f32>,
    /// Full placement color transform from a leaf's `<colorTransform>`
    /// child or `alpha` attribute (Java `GraphicContext.colorTransform`
    /// for the node). `None` falls back to the alpha-only tint.
    pub color_transform: Option<swf::ColorTransform>,
    /// `PlaceObject3` blend mode (`Some(Normal)` for shape/group
    /// placements after AUTO resolution, `None` for text placements
    /// whose Flex graphic context carries no blend mode).
    pub blend_mode: Option<swf::BlendMode>,
    /// `PlaceObject3` filter list (Java `placeObject` filter list,
    /// `FXG2SWFTranscoder.java:663-667`); `None` emits no list.
    pub filters: Option<Vec<swf::Filter>>,
    /// `PlaceObject3` clip depth: this placement masks everything at
    /// depths up to and including it (the `BitmapFill` clip structure,
    /// Java `FXG2SWFTranscoder.placeDefineShape`:
    /// `po3clip.setClipDepth(po3clip.depth+1)`).
    pub clip_depth: Option<u16>,
    pub target: FxgTarget,
}

/// What a placement puts on stage: an index into the owning sprite's
/// `shapes` or `groups`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxgTarget {
    Shape(usize),
    Group(usize),
}

/// Scale-grid rectangle in pixels `(left, top, right, bottom)` (Java
/// `ScalingGrid` from `scaleGrid{Left,Top,Right,Bottom}` attributes,
/// `GraphicNode.java:311-328`); the linker emits it as a
/// `DefineScalingGrid` splitter for the owning sprite.
pub type FxgScalingGrid = (f32, f32, f32, f32);

/// A `Group` lowered to its own frameless `DefineSprite` (reference layout:
/// children placed inside, the group placed in its parent).
#[derive(Debug, Clone, Default)]
pub struct FxgGroup {
    pub placements: Vec<FxgPlacement>,
    /// The group's own scale grid, when it defines one
    /// (`FXG2SWFTranscoder.group`, `:447-452`).
    pub scaling_grid: Option<FxgScalingGrid>,
}

/// Definition order of a sprite's shapes and groups: the transcoder defines
/// each leaf shape and each group sprite as it finishes it, so children
/// precede the group that places them and the root sprite comes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxgPiece {
    Shape(usize),
    Group(usize),
    Bitmap(usize),
}

/// A decoded `BitmapFill` image: the `DefineBitsLossless2` body
/// (premultiplied ARGB rows, zlib-wrapped at level 9 like the Java tag
/// encoder's `markComp()`). Bitmap fills reference it by its index in
/// the owning sprite's `bitmaps` (a slot the linker remaps).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxgBitmap {
    pub width: u16,
    pub height: u16,
    pub data: Vec<u8>,
}

/// Owned SWF-side sprite build for one graphic/definition.
#[derive(Debug, Clone, Default)]
pub struct FxgSwfSprite {
    pub shapes: Vec<swf::Shape>,
    pub groups: Vec<FxgGroup>,
    pub bitmaps: Vec<FxgBitmap>,
    pub order: Vec<FxgPiece>,
    /// Placements on the sprite's own stage (the root sprite's display list).
    pub placements: Vec<FxgPlacement>,
    pub gates: Vec<FxgGate>,
    /// The graphic's own scale grid (`Graphic` root attributes,
    /// `FXG2SWFTranscoder.transcode`, `:171-176`); root children do
    /// not inherit it as a 9-slice context (only `Group` ancestors
    /// contribute one, `GroupNode.addChild`/`createGraphicContext`).
    pub scaling_grid: Option<FxgScalingGrid>,
}

/// Full transcode: main graphic sprite plus one sprite per `Definition`.
#[derive(Debug, Clone, Default)]
pub struct FxgSwf {
    pub main: FxgSwfSprite,
    pub definitions: Vec<(String, FxgSwfSprite)>,
    /// Generated RichText wrapper classes for the main graphic
    /// (populated by [`fxg_to_swf_with_class`]; compiling and
    /// registering them is the caller's ASC/linker plumbing).
    pub text_wrappers: Vec<super::text::FxgTextWrapper>,
}

/// Lower one FXG document to SWF shapes (mirrors `svg_to_swf`).
///
/// `shape_id_base` numbers the emitted shapes. `Definition` bodies lower
/// into `definitions` (one sprite each); uses inline them at the use
/// transform.
pub fn fxg_to_swf(bytes: &[u8], shape_id_base: u16) -> Result<FxgSwf, String> {
    fxg_to_swf_with_images(bytes, shape_id_base, &[])
}

/// [`fxg_to_swf_with_images`] plus generated RichText wrapper
/// classes named from the graphic's `package`/`class_name`
/// (the Java `graphicClass` identity its `flexText` derives
/// suffixes from). Wrapper sprites stay the empty frameless
/// groups `emit_node` places for text elements.
pub fn fxg_to_swf_with_class(
    bytes: &[u8],
    shape_id_base: u16,
    images: &[(String, Vec<u8>)],
    package: &str,
    class_name: &str,
) -> Result<FxgSwf, String> {
    let mut out = fxg_to_swf_with_images(bytes, shape_id_base, images)?;
    out.text_wrappers = super::text::fxg_text_wrappers(bytes, package, class_name);
    Ok(out)
}

/// [`fxg_to_swf`] with the image payloads the document's `BitmapFill`
/// sources name (Java `parseSource`: `@Embed('a.png')` or a raw path →
/// key `a.png`, raw PNG bytes). A fill whose image is absent gates its
/// leaf instead of failing the view.
pub fn fxg_to_swf_with_images(
    bytes: &[u8],
    shape_id_base: u16,
    images: &[(String, Vec<u8>)],
) -> Result<FxgSwf, String> {
    let root = parse_fxg_tree(bytes)?;
    if root.name != "Graphic" {
        return Err(format!("expected FXG Graphic root, saw {}", root.name));
    }
    let mut defs: HashMap<String, Vec<FxgNode>> = HashMap::new();
    for child in &root.children {
        if child.name == "Library" {
            for def in &child.children {
                if def.name == "Definition"
                    && let Some(name) = def.attr("name")
                {
                    defs.insert(name.to_string(), def.children.clone());
                }
            }
        }
    }
    let identity = Transform::default();
    let file_version_v1 = root.attr("version") == Some("1.0");
    let mut cx = FxgCx::new(shape_id_base, images);
    cx.file_version_v1 = file_version_v1;
    let mut stage = Stage::default();
    // Java `transcode` processes a root mask before graphic
    // children; its clip depth covers those content children.
    let root_forwarded: Vec<&FxgNode> =
        mask::mask_child(&root).map_or_else(Vec::new, |m| mask::forwarded_children(m, &defs));
    if let Some(mask) = mask::mask_child(&root)
        && mask::mask_usable(&root, mask, &defs, &mut cx.gates)
        && let Some(group) = mask::effective_mask(mask, &defs)
    {
        let skipped = ["Library", "Private", "metadata", "mask", "filters"];
        let content_count = root
            .children
            .iter()
            .filter(|child| !skipped.contains(&child.name.as_str()))
            .count()
            + root_forwarded.len();
        mask::emit_mask_into(
            group,
            &identity,
            &defs,
            &mut cx,
            &mut stage,
            1,
            None,
            content_count,
        )?;
    }
    for child in &root.children {
        if child.name == "mask" {
            // Non-clip mask children forward as plain root
            // children (Java `MaskPropertyNode` delegate).
            for forwarded in &root_forwarded {
                emit_node(
                    forwarded, &identity, 1.0, &defs, &mut cx, &mut stage, 0, None, false,
                )?;
            }
            continue;
        }
        if child.name == "Library" || child.name == "Private" || child.name == "metadata" {
            continue;
        }
        // Root children inherit no scale-grid context: only `Group`
        // ancestors contribute one to a 9-sliced bitmap.
        emit_node(
            child, &identity, 1.0, &defs, &mut cx, &mut stage, 0, None, false,
        )?;
    }
    let mut main = cx.finish(std::mem::take(&mut stage.placements));
    main.scaling_grid = scaling_grid_of(&root);
    let mut out = FxgSwf {
        main,
        definitions: Vec::new(),
        text_wrappers: Vec::new(),
    };
    // Definitions lower in sorted-name order (deterministic).
    let mut shape_id = out.main.shapes.len() as u16 + shape_id_base;
    let mut names: Vec<String> = defs.keys().cloned().collect();
    names.sort();
    for name in names {
        let mut dcx = FxgCx::new(shape_id, images);
        dcx.file_version_v1 = file_version_v1;
        let mut dstage = Stage::default();
        if let Some(children) = defs.get(&name) {
            for child in children {
                // Definition content is a Java `GroupDefinitionNode`:
                // no scale-grid context reaches its children
                // (`GroupDefinitionNode.addChild` never sets a parent
                // graphic context).
                emit_node(
                    child,
                    &identity,
                    1.0,
                    &defs,
                    &mut dcx,
                    &mut dstage,
                    0,
                    None,
                    true,
                )?;
            }
        }
        shape_id = dcx.shape_id;
        let mut sprite = dcx.finish(std::mem::take(&mut dstage.placements));
        // Java `definition()` carries the groupDefinition's
        // scale grid onto the definition sprite (`:773-777`).
        if let Some([group]) = defs.get(&name).map(Vec::as_slice)
            && group.name == "Group"
        {
            sprite.scaling_grid = scaling_grid_of(group);
        }
        out.definitions.push((name, sprite));
    }
    Ok(out)
}

/// The node's own scale grid (`scaleGrid{Left,Top,Right,Bottom}`
/// attributes, unset components defaulting to 0) when it defines
/// one — any one attribute present defines the grid (Java
/// `definesScaleGrid`, `GraphicNode.java:311-328`).
pub(super) fn scaling_grid_of(node: &FxgNode) -> Option<FxgScalingGrid> {
    let get = |attr: &str| {
        node.attr(attr)
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
    };
    if [
        "scaleGridLeft",
        "scaleGridTop",
        "scaleGridRight",
        "scaleGridBottom",
    ]
    .iter()
    .any(|attr| node.attr(attr).is_some())
    {
        Some((
            get("scaleGridLeft"),
            get("scaleGridTop"),
            get("scaleGridRight"),
            get("scaleGridBottom"),
        ))
    } else {
        None
    }
}
