//! Definition-instance mask forms (fu13): Java
//! `placeObjectInstance` (`FXG2SWFTranscoder.java:739-759`)
//! places the definition sprite once, so an instance's mask
//! clips that single placement (`mask()` leaf else-branch
//! `po3.depth + 1`, `:599-603`) and instance-as-mask-content
//! clips likewise (`:577-580`). The port wraps definition
//! content in a sprite for these forms (inline lowering has
//! no single placement); both-compiler decoded structures
//! match modulo per-instance sprite duplication (Java reuses
//! one definition sprite across instances).

use flex_media::fxg::{FxgPiece, FxgTarget, fxg_to_swf};

const NS: &str = "http://ns.adobe.com/fxg/2008";
const MASK: &str = "<mask><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>";
const BLUR: &str = "<filters><BlurFilter blurX=\"3\"/></filters>";
const DEF: &str = "<Library><Definition name=\"MyDef\"><Group><Rect x=\"0\" y=\"0\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect></Group></Definition></Library>";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">{body}</Graphic>")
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
