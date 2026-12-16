//! `RichText`/`TextGraphic` `<filters>` lowering (fu11): Java
//! treats `<filters>` on a text root as a `GraphicContentNode`
//! property (`GraphicContentNode.java:159-165` collects
//! `FilterNode` children onto `node.filters`), and the Flex
//! text placement carries the list like any placement
//! (reference-probed: blur rides the text sprite placement,
//! wrapper closure unchanged). The port partitions `filters`
//! out of TLF content at the text root only — nested filters
//! inside TLF content still gate generation.

use flex_media::fxg::{FxgTarget, fxg_to_swf, fxg_to_swf_with_class};

const NS: &str = "http://ns.adobe.com/fxg/2008";
const BLUR: &str = "<filters><BlurFilter blurX=\"3\"/></filters>";

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"{NS}\" version=\"2.0\">{body}</Graphic>")
}

fn richtext(extra: &str, inner: &str) -> String {
    format!(
        "<RichText x=\"25\" y=\"175\" height=\"40\" width=\"300\" fontFamily=\"Arial\"{extra}>{inner}</RichText>"
    )
}

fn has_blur(filters: Option<&Vec<swf::Filter>>) -> bool {
    matches!(
        filters.map(Vec::as_slice),
        Some([swf::Filter::BlurFilter(_)])
    )
}

#[test]
fn richtext_filters_ride_placement() {
    let view = doc(&richtext(
        "",
        &format!("{BLUR}<content><div><p><span>FXG 2.0</span> text</p></div></content>"),
    ));
    let swf = fxg_to_swf(view.as_bytes(), 1).expect("filtered richtext");
    assert_eq!(swf.main.placements.len(), 1);
    assert!(
        has_blur(swf.main.placements[0].filters.as_ref()),
        "blur rides text placement"
    );
    assert!(swf.main.gates.iter().all(|g| g.element != "filters"));
}

#[test]
fn richtext_filters_do_not_gate_wrapper_generation() {
    let view = doc(&richtext(
        "",
        &format!("{BLUR}<content><div><p><span>FXG 2.0</span> text</p></div></content>"),
    ));
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "xrt").expect("emit");
    assert_eq!(
        out.text_wrappers.len(),
        1,
        "wrapper generated despite filters child"
    );
    assert!(
        out.text_wrappers[0].source.contains("FXG 2.0"),
        "wrapper carries the TLF text"
    );
}

#[test]
fn richtext_without_filters_placement_unfiltered() {
    let view = doc(&richtext(
        "",
        "<content><div><p><span>FXG 2.0</span> text</p></div></content>",
    ));
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "xrt").expect("emit");
    assert_eq!(out.text_wrappers.len(), 1);
    assert_eq!(out.main.placements[0].filters, None);
}

#[test]
fn nested_filters_inside_paragraph_still_gate_generation() {
    // Only the text-root partition applies; a `filters` element
    // inside TLF content remains an unknown content child.
    let view = doc(&richtext(
        "",
        &format!("<content><div><p>{BLUR}<span>x</span></p></div></content>"),
    ));
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "xrt").expect("emit");
    assert!(
        out.text_wrappers.is_empty(),
        "nested filters gate generation"
    );
}

#[test]
fn masked_group_hoists_richtext_filters() {
    // Java `group()` hoist reads the sole child's filter list
    // (`:458-495`) for any GraphicContentNode, including text.
    let mask = "<mask><Group><Ellipse width=\"120\" height=\"90\"><fill><SolidColor color=\"#000000\"/></fill></Ellipse></Group></mask>";
    let body = format!(
        "<Group>{mask}{}</Group>",
        richtext(
            "",
            &format!("{BLUR}<content><div><p><span>t</span></p></div></content>")
        )
    );
    let swf = fxg_to_swf(doc(&body).as_bytes(), 1).expect("masked richtext group");
    // mask sprite + empty text sprite + MaskFilter sprite + group sprite
    assert_eq!(swf.main.groups.len(), 4, "order: {:?}", swf.main.order);
    let outer = &swf.main.groups[3].placements;
    assert_eq!(outer.len(), 1);
    assert!(
        has_blur(outer[0].filters.as_ref()),
        "hoisted list on MaskFilter placement"
    );
    let inner = &swf.main.groups[2].placements;
    assert_eq!(inner[0].clip_depth, Some(2));
    assert_eq!(inner[1].filters, None, "text placement cleared by hoist");
    assert_eq!(swf.main.placements[0].filters, None);
    assert_eq!(swf.main.placements[0].target, FxgTarget::Group(3));
}
