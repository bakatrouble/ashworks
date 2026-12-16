//! Masked-group filter deferral/hoisting (Java `group()`,
//! `FXG2SWFTranscoder.java:454-519`): own filters defer to a
//! `MaskFilter` sprite and also ride the group placement; a sole
//! content child's list hoists; otherwise children carry directly.

use flex_media::fxg::*;

const MASK: &str = "<mask><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>";
const BLUR: &str = "<filters><BlurFilter blurX=\"3\"/></filters>";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">{body}</Graphic>")
}

fn rect(x: u32, color: &str, filtered: bool) -> String {
    let filters = if filtered { BLUR } else { "" };
    format!(
        "<Rect x=\"{x}\" y=\"0\" width=\"40\" height=\"30\"><fill><SolidColor color=\"{color}\"/></fill>{filters}</Rect>"
    )
}

fn has_blur(place: &FxgPlacement) -> bool {
    matches!(place.filters.as_deref(), Some([swf::Filter::BlurFilter(_)]))
}

#[test]
fn masked_group_plain_clip_structure() {
    let view = doc(&format!(
        "<Group>{MASK}{}{}</Group>",
        rect(0, "#FF0000", false),
        rect(50, "#00FF00", false)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(swf.main.shapes.len(), 3);
    assert_eq!(swf.main.groups.len(), 2, "mask sprite + group sprite");
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Shape(1),
            FxgPiece::Shape(2),
            FxgPiece::Group(1),
        ]
    );
    let group = &swf.main.groups[1].placements;
    assert_eq!(group.len(), 3);
    assert_eq!(group[0].target, FxgTarget::Group(0));
    assert_eq!(group[0].clip_depth, Some(3));
    assert_eq!(group[1].target, FxgTarget::Shape(1));
    assert_eq!(group[2].target, FxgTarget::Shape(2));
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(1));
    assert_eq!(swf.main.placements[0].filters, None);
    assert!(swf.main.gates.is_empty());
}

#[test]
fn masked_group_single_child_hoists_filters() {
    let view = doc(&format!(
        "<Group>{MASK}{}</Group>",
        rect(0, "#FF0000", true)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(swf.main.groups.len(), 3, "mask + MaskFilter + group");
    assert_eq!(
        swf.main.order,
        vec![
            FxgPiece::Shape(0),
            FxgPiece::Group(0),
            FxgPiece::Shape(1),
            FxgPiece::Group(1),
            FxgPiece::Group(2),
        ]
    );
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(2));
    assert_eq!(swf.main.placements[0].filters, None);
    let outer = &swf.main.groups[2].placements;
    assert_eq!(outer.len(), 1);
    assert_eq!(outer[0].target, FxgTarget::Group(1));
    assert!(
        has_blur(&outer[0]),
        "hoisted list rides MaskFilter placement"
    );
    let inner = &swf.main.groups[1].placements;
    assert_eq!(inner[0].clip_depth, Some(2));
    assert_eq!(inner[1].target, FxgTarget::Shape(1));
    assert_eq!(inner[1].filters, None, "child list cleared by hoist");
}

#[test]
fn masked_group_own_filters_defer_and_ride_placement() {
    let view = doc(&format!(
        "<Group>{BLUR}{MASK}{}{}</Group>",
        rect(0, "#FF0000", false),
        rect(50, "#00FF00", false)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(swf.main.groups.len(), 3, "mask + MaskFilter + group");
    assert!(
        has_blur(&swf.main.placements[0]),
        "Java :454 placement also carries"
    );
    let outer = &swf.main.groups[2].placements;
    assert_eq!(outer[0].target, FxgTarget::Group(1));
    assert!(has_blur(&outer[0]), "deferred list on MaskFilter placement");
    for place in &swf.main.groups[1].placements {
        assert_eq!(place.filters, None, "children unfiltered");
    }
}

#[test]
fn masked_group_own_filters_keep_child_filters_direct() {
    let view = doc(&format!(
        "<Group>{BLUR}{MASK}{}{}</Group>",
        rect(0, "#FF0000", true),
        rect(50, "#00FF00", false)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(swf.main.groups.len(), 3);
    let inner = &swf.main.groups[1].placements;
    assert!(has_blur(&inner[1]), "child carries its own list directly");
    assert_eq!(inner[2].filters, None);
    assert!(has_blur(&swf.main.placements[0]));
}

#[test]
fn masked_group_multi_child_filters_stay_direct() {
    // Java compares list identity (`:476`); distinct DOM lists
    // never hoist, including the sole-filtered-child-of-two case.
    for body in [
        format!("{}{}", rect(0, "#FF0000", true), rect(50, "#00FF00", false)),
        format!("{}{}", rect(0, "#FF0000", true), rect(50, "#00FF00", true)),
    ] {
        let view = doc(&format!("<Group>{MASK}{body}</Group>"));
        let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
        assert_eq!(swf.main.groups.len(), 2, "mask + group only, no MaskFilter");
        assert!(has_blur(&swf.main.groups[1].placements[1]));
        assert_eq!(swf.main.placements[0].filters, None);
    }
}

#[test]
fn masked_group_empty_children_clip_to_self() {
    let view = doc(&format!("<Group>{MASK}</Group>"));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(swf.main.shapes.len(), 1);
    assert_eq!(swf.main.groups.len(), 2);
    let mask_place = &swf.main.groups[1].placements[0];
    assert_eq!(mask_place.depth, 1);
    assert_eq!(mask_place.clip_depth, Some(1));
}

#[test]
fn masked_group_child_group_does_not_hoist() {
    // Sole child is a Group: Java hoists only that group's own
    // (absent) list; the grandchild carries directly.
    let view = doc(&format!(
        "<Group>{MASK}<Group>{}</Group></Group>",
        rect(0, "#FF0000", true)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("masked group");
    assert_eq!(swf.main.groups.len(), 3, "mask + inner group + outer group");
    let outer = &swf.main.groups[2].placements;
    assert_eq!(outer[0].clip_depth, Some(2));
    assert_eq!(outer[1].filters, None);
    assert!(has_blur(&swf.main.groups[1].placements[0]));
}

#[test]
fn nested_masked_groups_compose() {
    let view = doc(&format!(
        "<Group>{MASK}<Group>{MASK}{}</Group></Group>",
        rect(0, "#FF0000", true)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("nested masked");
    assert_eq!(swf.main.groups.len(), 5);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(4));
    assert_eq!(swf.main.placements[0].filters, None);
    let outer = &swf.main.groups[4].placements;
    assert_eq!(outer[0].clip_depth, Some(2));
    assert_eq!(outer[1].target, FxgTarget::Group(3));
    assert!(has_blur(&swf.main.groups[3].placements[0]));
    let filter_inner = &swf.main.groups[2].placements;
    assert_eq!(filter_inner[0].clip_depth, Some(2));
    assert_eq!(filter_inner[1].filters, None);
}

#[test]
fn masked_group_non_group_mask_child_forwards_plainly() {
    // Java `MaskPropertyNode.addChild`: non-`MaskingNode` mask
    // children forward to the parent as plain children; the
    // following `Group` still becomes the clip mask.
    let view = doc(&format!(
        "<Group><mask><Rect x=\"5\" y=\"5\" width=\"10\" height=\"10\"/><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>{}</Group>",
        rect(0, "#FF0000", false)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("forwarded mask child");
    assert_eq!(
        swf.main.shapes.len(),
        3,
        "mask ellipse + forwarded rect + content"
    );
    assert_eq!(swf.main.groups.len(), 2, "mask sprite + group sprite");
    assert!(swf.main.gates.iter().all(|g| g.element != "mask"));
    let group = &swf.main.groups[1].placements;
    assert_eq!(group.len(), 3);
    assert_eq!(
        group[0].clip_depth,
        Some(3),
        "clip covers forwarded + content"
    );
    assert_eq!(group[1].target, FxgTarget::Shape(1), "forwarded rect plain");
    assert_eq!(group[1].clip_depth, None);
    assert_eq!(group[2].target, FxgTarget::Shape(2));
}

#[test]
fn alpha_mask_gates_without_emitting_mask() {
    let view = doc(&format!(
        "<Group maskType=\"alpha\">{MASK}{}</Group>",
        rect(0, "#FF0000", true)
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("alpha mask");
    assert_eq!(swf.main.shapes.len(), 1, "mask ellipse not emitted");
    assert_eq!(swf.main.groups.len(), 1, "group sprite only");
    assert!(
        swf.main
            .gates
            .iter()
            .any(|g| g.element == "mask" && g.reason.contains("advanced-graphics")),
        "gate recorded: {:?}",
        swf.main.gates
    );
    assert!(has_blur(&swf.main.groups[0].placements[0]));
}
