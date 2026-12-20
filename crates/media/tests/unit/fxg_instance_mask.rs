//! Definition-instance mask forms (fu13): Java
//! `placeObjectInstance` (`FXG2SWFTranscoder.java:739-759`)
//! places the definition sprite once, so an instance's mask
//! clips that single placement (`mask()` leaf else-branch
//! `po3.depth + 1`, `:599-603`) and instance-as-mask-content
//! clips likewise (`:577-580`). The port wraps definition
//! content in a sprite for these forms (inline lowering has
//! no single placement); both-compiler decoded structures
//! match modulo per-instance sprite duplication (Java reuses
//! one definition sprite across instances; the port memoizes
//! the wrapped sprite per definition + ambient context, fu14/15).

use flex_media::fxg::{FxgPiece, FxgTarget, fxg_to_swf, fxg_to_swf_with_images};

const NS: &str = "http://ns.adobe.com/fxg/2008";
const MASK: &str = "<mask><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>";
const BLUR: &str = "<filters><BlurFilter blurX=\"3\"/></filters>";
const DEF: &str = "<Library><Definition name=\"MyDef\"><Group><Rect x=\"0\" y=\"0\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group></Definition></Library>";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">{body}</Graphic>")
}

/// Collect fill-style kinds under a group sprite (test helper).
fn fill_kinds(
    swf: &flex_media::fxg::FxgSwf,
    group_idx: usize,
    depth: usize,
    out: &mut Vec<&'static str>,
) {
    if depth > 4 {
        return;
    }
    for place in &swf.main.groups[group_idx].placements {
        match place.target {
            FxgTarget::Shape(i) => {
                for fill in &swf.main.shapes[i].styles.fill_styles {
                    out.push(match fill {
                        swf::FillStyle::Bitmap { .. } => "bitmap",
                        swf::FillStyle::Color(_) => "color",
                        _ => "other",
                    });
                }
            }
            FxgTarget::Group(g) => fill_kinds(swf, g, depth + 1, out),
        }
    }
}

fn has_blur(place: &flex_media::fxg::FxgPlacement) -> bool {
    matches!(place.filters.as_deref(), Some([swf::Filter::BlurFilter(_)]))
}

#[test]
fn instance_with_clip_mask_places_sprite_clipped() {
    let view = doc(&format!("{DEF}<MyDef x=\"10\" y=\"10\">{MASK}</MyDef>"));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked instance");
    assert!(
        swf.main.gates.iter().all(|g| g.element != "mask"),
        "gates: {:?}",
        swf.main.gates
    );
    // mask ellipse shape + mask sprite, rect shape + instance sprite
    assert_eq!(swf.main.shapes.len(), 2);
    assert_eq!(swf.main.groups.len(), 2);
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Shape(1),
            FxgPiece::Group(1),
        ]
    );
    let root = &swf.main.placements;
    assert_eq!(root.len(), 2);
    assert_eq!(root[0].target, FxgTarget::Group(0));
    assert_eq!(
        root[0].clip_depth,
        Some(2),
        "leaf else-branch: mask depth + 1"
    );
    assert_eq!(
        root[1].target,
        FxgTarget::Group(1),
        "definition sprite placed once"
    );
    // Instance transform rides the sprite placement (10,10 px = 200 twips).
    assert_eq!(
        (root[1].matrix.tx.get(), root[1].matrix.ty.get()),
        (200, 200)
    );
    // Mask placement carries the instance transform too (concat).
    assert_eq!(
        (root[0].matrix.tx.get(), root[0].matrix.ty.get()),
        (200, 200)
    );
}

#[test]
fn instance_with_mask_and_filters_defers() {
    let view = doc(&format!(
        "{DEF}<MyDef x=\"10\" y=\"10\">{MASK}{BLUR}</MyDef>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked filtered instance");
    assert_eq!(
        swf.main.groups.len(),
        3,
        "mask + instance + MaskFilter wrap"
    );
    let root = &swf.main.placements[0];
    assert_eq!(root.target, FxgTarget::Group(2));
    assert!(has_blur(root), "deferred list on MaskFilter placement");
    let inner = &swf.main.groups[2].placements;
    assert_eq!(inner[0].clip_depth, Some(2));
    assert_eq!(inner[1].target, FxgTarget::Group(1));
    assert_eq!(inner[1].filters, None, "instance list deferred outward");
}

#[test]
fn mask_content_instance_clips_masked_group() {
    let view = doc(&format!(
        "{DEF}<Group><mask><MyDef/></mask><Rect width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("instance mask content");
    assert!(
        swf.main.gates.iter().all(|g| g.element != "mask"),
        "no mask gate: {:?}",
        swf.main.gates
    );
    // groups: instance-definition sprite (mask content), mask
    // sprite is the outer group itself... structure: shapes =
    // definition rect + content rect; group sprite places the
    // wrapped instance sprite clipped, then the content rect.
    let outer = swf
        .main
        .groups
        .iter()
        .find(|g| g.placements.len() == 2)
        .expect("outer group with mask + content");
    assert_eq!(outer.placements[0].clip_depth, Some(2));
    assert_eq!(outer.placements[0].target, FxgTarget::Group(0));
}

#[test]
fn instance_alpha_mask_gates_mask_but_places_sprite() {
    let view = doc(&format!(
        "{DEF}<MyDef x=\"10\" y=\"10\" maskType=\"alpha\">{MASK}</MyDef>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("alpha-masked instance");
    assert!(
        swf.main
            .gates
            .iter()
            .any(|g| g.element == "mask" && g.reason.contains("advanced-graphics")),
        "gate recorded: {:?}",
        swf.main.gates
    );
    // Instance sprite still placed (mask ellipse not emitted).
    assert_eq!(swf.main.shapes.len(), 1, "only the definition rect");
    assert_eq!(swf.main.placements.len(), 1);
    assert_eq!(swf.main.placements[0].clip_depth, None);
}

#[test]
fn two_masked_instances_share_definition_sprite() {
    // Fu14 reuse: Java defines the definition sprite once
    // (`placeObjectInstance` `:743-752`); the port memoizes the
    // wrapped sprite per definition + grid context.
    let view = doc(&format!(
        "{DEF}<MyDef x=\"10\" y=\"10\">{MASK}</MyDef><MyDef x=\"60\" y=\"10\">{MASK}</MyDef>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("two masked instances");
    // mask sprite, shared instance sprite, mask sprite
    assert_eq!(swf.main.groups.len(), 3, "order: {:?}", swf.main.order);
    let inst_targets: Vec<FxgTarget> = swf
        .main
        .placements
        .iter()
        .filter(|p| p.clip_depth.is_none())
        .map(|p| p.target)
        .collect();
    assert_eq!(inst_targets.len(), 2);
    assert_eq!(
        inst_targets[0], inst_targets[1],
        "one shared definition sprite"
    );
    // Per-instance transforms still differ.
    assert_eq!(swf.main.placements[1].matrix.tx.get(), 200);
    assert_eq!(swf.main.placements[3].matrix.tx.get(), 1200);
    // Each mask clips only its own instance (leaf depth + 1).
    assert_eq!(swf.main.placements[0].clip_depth, Some(2));
    assert_eq!(swf.main.placements[2].clip_depth, Some(4));
}

#[test]
fn different_definitions_never_share() {
    let view = doc(&format!(
        "{DEF}<Library><Definition name=\"OtherDef\"><Group><Rect x=\"0\" y=\"0\" width=\"20\" height=\"20\"><fill><SolidColor color=\"#00FF00\"/></fill></Rect></Group></Definition></Library><MyDef>{MASK}</MyDef><OtherDef>{MASK}</OtherDef>"
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("two definitions");
    // mask, MyDef sprite, mask, OtherDef sprite
    assert_eq!(swf.main.groups.len(), 4, "order: {:?}", swf.main.order);
    assert_ne!(
        swf.main.placements[1].target, swf.main.placements[3].target,
        "distinct definitions get distinct sprites"
    );
}

#[test]
fn wrapped_definition_carries_scale_grid() {
    // Java `definition()` carries the groupDefinition scale
    // grid onto the definition sprite (`:773-777`).
    let def = "<Library><Definition name=\"GridDef\"><Group scaleGridLeft=\"10\" scaleGridTop=\"5\"><Rect width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group></Definition></Library>";
    let view = doc(&format!("{def}<GridDef>{MASK}</GridDef>"));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("grid definition instance");
    let FxgTarget::Group(inst_index) = swf.main.placements[1].target else {
        panic!("instance placement is a group sprite");
    };
    let inst = &swf.main.groups[inst_index];
    assert_eq!(inst.scaling_grid, Some((10.0, 5.0, 0.0, 0.0)));
}

#[test]
fn inline_definition_group_carries_scale_grid_too() {
    // Inline parity: the definition Group lowered via
    // emit_group already sets the sprite grid (fu7 path).
    let def = "<Library><Definition name=\"GridDef\"><Group scaleGridLeft=\"10\" scaleGridTop=\"5\"><Rect width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group></Definition></Library>";
    let view = doc(&format!("{def}<GridDef/>"));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("inline grid instance");
    assert_eq!(swf.main.groups[0].scaling_grid, Some((10.0, 5.0, 0.0, 0.0)));
}

fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

#[test]
fn same_definition_across_mask_contexts_builds_separate_sprites() {
    // Fu15 corrective: wrapped content depends on ambient
    // `in_mask` (bitmap leaves degrade to solid rects inside
    // mask content). The same definition first wrapped
    // OUTSIDE a mask (real bitmap) must not be reused INSIDE
    // mask content (solid degradation), and vice versa.
    let def = "<Library><Definition name=\"BmpDef\"><Group><BitmapImage source=\"a.png\" fillMode=\"clip\" width=\"80\" height=\"90\"/></Group></Definition></Library>";
    let view = doc(&format!(
        "{def}<BmpDef>{MASK}</BmpDef><Group><mask><BmpDef/></mask><Rect width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group>"
    ));
    let images = vec![("a.png".to_string(), png_2x2())];
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images).expect("cross-context instances");
    // Root: [mask sprite (clip), outside instance sprite, outer group]
    let FxgTarget::Group(outside_idx) = swf.main.placements[1].target else {
        panic!("outside instance is a group sprite");
    };
    let FxgTarget::Group(outer_idx) = swf.main.placements[2].target else {
        panic!("outer group placement");
    };
    let FxgTarget::Group(inside_idx) = swf.main.groups[outer_idx].placements[0].target else {
        panic!("mask-content instance is a group sprite");
    };
    assert_ne!(
        outside_idx, inside_idx,
        "mask-context content must not reuse the outside sprite"
    );
    // Outside sprite carries the real bitmap fill; inside sprite
    // carries the solid-rect degradation (isPartofClipMask).
    let mut outside_fills = Vec::new();
    fill_kinds(&swf, outside_idx, 0, &mut outside_fills);
    assert!(
        outside_fills.contains(&"bitmap"),
        "outside sprite carries real bitmap fill: {outside_fills:?}"
    );
    let mut inside_fills = Vec::new();
    fill_kinds(&swf, inside_idx, 0, &mut inside_fills);
    assert!(
        !inside_fills.is_empty() && inside_fills.iter().all(|k| *k == "color"),
        "inside-mask sprite carries only solid degradation: {inside_fills:?}"
    );
}

#[test]
fn definitions_sprite_carries_scale_grid() {
    // Java `definition()` (`:773-777`) sets the definition
    // sprite's scaling grid from the groupDefinition.
    let def = "<Library><Definition name=\"GridDef\"><Group scaleGridLeft=\"10\" scaleGridTop=\"5\"><Rect width=\"40\" height=\"30\"/></Group></Definition><Definition name=\"PlainDef\"><Group><Rect width=\"40\" height=\"30\"/></Group></Definition></Library>";
    let swf = fxg_to_swf(doc(def).as_bytes(), 1).expect("definitions");
    let grid_def = swf
        .definitions
        .iter()
        .find(|(name, _)| name == "GridDef")
        .expect("GridDef sprite");
    assert_eq!(grid_def.1.scaling_grid, Some((10.0, 5.0, 0.0, 0.0)));
    let plain_def = swf
        .definitions
        .iter()
        .find(|(name, _)| name == "PlainDef")
        .expect("PlainDef sprite");
    assert_eq!(plain_def.1.scaling_grid, None);
}

#[test]
fn unmasked_instance_still_inlines() {
    // Control: the inline path is unchanged for unmasked uses.
    let view = doc(&format!("{DEF}<MyDef x=\"10\" y=\"10\"/>"));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("plain instance");
    assert_eq!(swf.main.groups.len(), 1, "definition content group only");
    assert_eq!(swf.main.placements.len(), 1);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(0));
    assert_eq!(
        (
            swf.main.placements[0].matrix.tx.get(),
            swf.main.placements[0].matrix.ty.get()
        ),
        (200, 200)
    );
}
