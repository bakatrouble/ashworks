//! FXG text wrapper generation tests (slice G):
//! `fxg_text_wrappers` output (deterministic counter names,
//! document-order attributes) against the reference
//! `FlexFXG2SWFTranscoder.flexText` generation shape
//! (keep-generated fxg-14/19/23 + crafted graphic-attr probe).

use flex_media::{
    FxgMapping, FxgPiece, FxgTarget, fxg_text_wrappers, fxg_to_swf, fxg_to_swf_with_class,
    transcode_fxg,
};

const FXG14: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><RichText color=\"#112233\" fontSize=\"14\"><content><p><span>Rich </span></p><div><p><span>block</span></p></div></content></RichText></Graphic>";
const FXG19: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><RichText blockProgression=\"rl\" direction=\"ltr\" justificationRule=\"space\" leadingModel=\"auto\" textAlign=\"center\"><content><p textAlign=\"justify\"><span fontStyle=\"italic\">Hi </span><a href=\"http://example.com\">link</a><tcy>12</tcy><br/><tab/>x</p></content></RichText></Graphic>";

fn only_wrapper(view: &str, class: &str) -> flex_media::FxgTextWrapper {
    let wrappers = fxg_text_wrappers(view.as_bytes(), "fxg.views", class);
    assert_eq!(wrappers.len(), 1, "wrappers: {wrappers:?}");
    wrappers.into_iter().next().unwrap()
}

fn assert_order(source: &str, needles: &[&str]) {
    let mut at = 0usize;
    for needle in needles {
        let found = source[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} missing after offset {at}:\n{source}"));
        at += found + needle.len();
    }
}

#[test]
fn fxg14_wrapper_matches_reference_shape() {
    let wrapper = only_wrapper(FXG14, "x14");
    // Deterministic counter suffix (phase-out of the reference's
    // unseeded-Random suffix): first text root is `_Text0`.
    assert_eq!(wrapper.class_name, "x14_Text0");
    assert_eq!(wrapper.qualified_name, "fxg.views.x14_Text0");
    // Reference generated-unit naming uses path separators
    // (link-report staged evidence fxg-14/19/23).
    assert_eq!(wrapper.unit_name, "fxg/views/x14_Text0.as");
    let s = &wrapper.source;
    assert!(s.starts_with("package fxg.views\n{\n\nimport flash.events.Event;\n"));
    assert!(s.contains("public class x14_Text0 extends SpriteVisualElement\n"));
    assert!(s.contains("        this.nestedSpriteVisualElement = true;\n"));
    assert_order(
        s,
        &[
            "var textElement:RichText = new RichText();",
            "textElement.setStyle(\"color\", \"#112233\");",
            "textElement.setStyle(\"fontSize\", \"14\");",
            "var paragraphElement:ParagraphElement = new ParagraphElement();",
            "spanContent.push(\"Rich \");",
            "spanElement.mxmlChildren = spanContent;",
            "paragraphContent.push(spanElement);",
            "var divElement1:DivElement = new DivElement();",
            "var divContent1:Array = [];",
            "paragraphElement = new ParagraphElement();",
            "paragraphContent = [];",
            "spanContent.push(\"block\");",
            "divContent1.push(paragraphElement);",
            "divElement1.mxmlChildren = divContent1;",
            "textContent.push(divElement1);",
            "textElement.content = textContent;",
            "_richTextComponent = textElement;",
            "addChild(textElement);",
            "override public function set moduleFactory(factory:IFlexModuleFactory):void",
            "_richTextComponent.regenerateStyleCache(true);",
        ],
    );
}

#[test]
fn fxg19_styles_document_order_and_inline_kinds() {
    let wrapper = only_wrapper(FXG19, "x19");
    assert_order(
        &wrapper.source,
        &[
            // Document order (phase-out of HashMap(4) bucket order).
            "textElement.setStyle(\"blockProgression\", \"rl\");",
            "textElement.setStyle(\"direction\", \"ltr\");",
            "textElement.setStyle(\"justificationRule\", \"space\");",
            "textElement.setStyle(\"leadingModel\", \"auto\");",
            "textElement.setStyle(\"textAlign\", \"center\");",
            "paragraphElement.textAlign = \"justify\";",
            "spanElement.fontStyle = \"italic\";",
            "spanContent.push(\"Hi \");",
            "linkElement.href = \"http://example.com\";",
            "linkContent.push(\"link\");",
            "tcyContent.push(\"12\");",
            "paragraphContent.push(new BreakElement());",
            "var tabElement:TabElement = new TabElement();",
            "paragraphContent.push(tabElement);",
            "paragraphContent.push(\"x\");",
        ],
    );
}

#[test]
fn graphic_attrs_on_richtext_assign_directly() {
    // Crafted probe: x/y/width/height/alpha/visible assign directly
    // (unquoted), id quoted, fontSize a style — all in document order.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText x=\"5\" y=\"6\" width=\"70\" height=\"80\" alpha=\"0.5\" visible=\"true\" id=\"foo\" fontSize=\"12\"><content><p><span>T</span></p></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xp");
    assert_order(
        &wrapper.source,
        &[
            "textElement.x = 5;",
            "textElement.y = 6;",
            "textElement.width = 70;",
            "textElement.height = 80;",
            "textElement.alpha = 0.5;",
            "textElement.visible = true;",
            "textElement.id = \"foo\";",
            "textElement.setStyle(\"fontSize\", \"12\");",
        ],
    );
}

#[test]
fn text_content_is_string_escaped() {
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><span>a\"b\\c</span></p></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xe");
    assert!(
        wrapper
            .source
            .contains("spanContent.push(\"a\\\"b\\\\c\");"),
        "{}",
        wrapper.source
    );
}

#[test]
fn classify_marks_text_as_wrapper_not_gate() {
    let sprite = transcode_fxg(FXG14.as_bytes()).expect("classify");
    assert!(
        sprite
            .shapes
            .iter()
            .any(|s| s.mapping == FxgMapping::TextWrapper),
        "{:?}",
        sprite.shapes
    );
    assert!(
        !sprite.gates.iter().any(|g| g.element == "text"),
        "{:?}",
        sprite.gates
    );
}

#[test]
fn with_class_attaches_wrappers_old_api_does_not() {
    let with_class =
        fxg_to_swf_with_class(FXG14.as_bytes(), 1, &[], "fxg.views", "x14").expect("emit");
    assert_eq!(with_class.text_wrappers.len(), 1);
    assert_eq!(
        with_class.text_wrappers[0]
            .qualified_name
            .split('.')
            .count(),
        3
    );
    // SWF side unchanged: empty frameless group placed by root.
    assert!(with_class.main.shapes.is_empty());
    assert_eq!(with_class.main.groups.len(), 1);
    let plain = fxg_to_swf(FXG14.as_bytes(), 1).expect("emit");
    assert!(plain.text_wrappers.is_empty());
}

#[test]
fn richtext_emits_empty_group_placed_once_at_identity() {
    // Slice L pin (ref fxg-14): the text sprite is frameless and
    // tagless (frames=0, no children); the main sprite places it
    // once at depth 1 with an identity matrix.
    let out = fxg_to_swf_with_class(FXG14.as_bytes(), 1, &[], "fxg.views", "x14").expect("emit");
    assert_eq!(out.main.groups.len(), 1);
    assert!(out.main.groups[0].placements.is_empty());
    assert_eq!(out.main.order, vec![FxgPiece::Group(0)]);
    assert_eq!(out.main.placements.len(), 1);
    let place = &out.main.placements[0];
    assert_eq!(place.target, FxgTarget::Group(0));
    assert_eq!(place.depth, 1);
    assert_eq!((place.matrix.tx.get(), place.matrix.ty.get()), (0, 0));
    assert_eq!(place.matrix.a.to_f32(), 1.0);
    assert_eq!(place.matrix.d.to_f32(), 1.0);
}

#[test]
fn richtext_xy_offset_is_dropped_by_flex_context() {
    // `FlexRichTextNode.createGraphicContext`
    // (`FlexRichTextNode.java:78-94`): x/y/scale/rotation/blendMode/
    // alpha are set as AS3 properties instead, so the SWF placement
    // rides the identity transform with no blend byte.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText x=\"5\" y=\"7.5\"><content><p><span>t</span></p></content></RichText></Graphic>";
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "xr").expect("emit");
    assert_eq!(out.main.placements.len(), 1);
    let place = &out.main.placements[0];
    assert_eq!((place.matrix.tx.get(), place.matrix.ty.get()), (0, 0));
    assert_eq!(place.blend_mode, None);
}

#[test]
fn textgraphic_classifies_wrapper_and_emits_empty_group() {
    // Slice L pin (ref fxgv1-00): TextGraphic classifies as a
    // text wrapper (no gate) and emits the same empty group,
    // placed after the sibling Rect shape.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"1.0\"><Rect x=\"10\" y=\"10\" width=\"40\" height=\"40\"><fill><SolidColor color=\"#FF0000\"/></fill></Rect><TextGraphic fontFamily=\"Verdana\"><content><p><span>v1 0</span></p></content></TextGraphic></Graphic>";
    let sprite = transcode_fxg(view.as_bytes()).expect("classify");
    assert!(
        sprite
            .shapes
            .iter()
            .any(|s| s.mapping == FxgMapping::TextWrapper),
        "{:?}",
        sprite.shapes
    );
    assert!(
        !sprite.gates.iter().any(|g| g.element == "text"),
        "{:?}",
        sprite.gates
    );
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "v0").expect("emit");
    assert_eq!(out.main.groups.len(), 1);
    assert!(out.main.groups[0].placements.is_empty());
    assert_eq!(out.main.placements.len(), 2);
    assert_eq!(out.main.placements[0].target, FxgTarget::Shape(0));
    assert_eq!(out.main.placements[0].depth, 1);
    assert_eq!(out.main.placements[1].target, FxgTarget::Group(0));
    assert_eq!(out.main.placements[1].depth, 2);
}

#[test]
fn link_formats_generate_tlf_properties() {
    // Recorded mf-fxg-richtext-formats shape: link*Format
    // TextLayoutFormat children on div/p/a/tcy. Java
    // `generateProperties` (FlexFXG2SWFTranscoder.java:936-968)
    // emits a TextLayoutFormat var per property before the
    // element's content children; the port previously gated
    // the whole wrapper (no wrapper generated at all).
    // Verbatim recorded case body (mf-fxg-richtext-formats).
    let view = concat!(
        "<Graphic version=\"2.0\" xmlns=\"http://ns.adobe.com/fxg/2008\">\n",
        "  <RichText x=\"0\" y=\"0\" width=\"360\" height=\"220\" fontFamily=\"Arial\" fontSize=\"13\">\n",
        "    <content>\n",
        "      <div>\n",
        "        <linkActiveFormat><TextLayoutFormat color=\"#FF0000\" fontWeight=\"bold\" fontStyle=\"italic\" textDecoration=\"underline\"/></linkActiveFormat>\n",
        "        <linkHoverFormat><TextLayoutFormat color=\"#00FF00\" fontWeight=\"normal\"/></linkHoverFormat>\n",
        "        <linkNormalFormat><TextLayoutFormat color=\"#0000FF\" fontStyle=\"normal\"/></linkNormalFormat>\n",
        "        <p>\n",
        "          <linkActiveFormat><TextLayoutFormat color=\"#111111\"/></linkActiveFormat>\n",
        "          <linkHoverFormat><TextLayoutFormat color=\"#222222\"/></linkHoverFormat>\n",
        "          <linkNormalFormat><TextLayoutFormat color=\"#333333\"/></linkNormalFormat>\n",
        "          <span fontSize=\"15\" fontStyle=\"italic\" fontWeight=\"bold\" kerning=\"on\">styled</span>\n",
        "          <a href=\"http://example.com\">\n",
        "            <linkActiveFormat><TextLayoutFormat color=\"#AA0000\"/></linkActiveFormat>\n",
        "            <linkHoverFormat><TextLayoutFormat color=\"#00AA00\"/></linkHoverFormat>\n",
        "            <linkNormalFormat><TextLayoutFormat color=\"#0000AA\"/></linkNormalFormat>\n",
        "            link text\n",
        "          </a>\n",
        "          <tcy>\n",
        "            <linkActiveFormat><TextLayoutFormat color=\"#AABBCC\"/></linkActiveFormat>\n",
        "            <linkHoverFormat><TextLayoutFormat color=\"#DDEEFF\"/></linkHoverFormat>\n",
        "            <linkNormalFormat><TextLayoutFormat color=\"#123456\"/></linkNormalFormat>\n",
        "            vertical\n",
        "          </tcy>\n",
        "          <br/><tab/>tail\n",
        "        </p>\n",
        "      </div>\n",
        "    </content>\n",
        "  </RichText>\n",
        "</Graphic>"
    );
    let wrapper = only_wrapper(view, "xf");
    assert_order(
        &wrapper.source,
        &[
            "var divElement1:DivElement = new DivElement();",
            "var tlfElement:TextLayoutFormat = new TextLayoutFormat();",
            "tlfElement.color = \"#FF0000\";",
            "tlfElement.fontWeight = \"bold\";",
            "tlfElement.fontStyle = \"italic\";",
            "tlfElement.textDecoration = \"underline\";",
            "divElement1.linkActiveFormat = tlfElement;",
            "tlfElement = new TextLayoutFormat();",
            "tlfElement.color = \"#00FF00\";",
            "divElement1.linkHoverFormat = tlfElement;",
            "tlfElement = new TextLayoutFormat();",
            "tlfElement.color = \"#0000FF\";",
            "divElement1.linkNormalFormat = tlfElement;",
            "var paragraphElement:ParagraphElement = new ParagraphElement();",
            "tlfElement = new TextLayoutFormat();",
            "tlfElement.color = \"#111111\";",
            "paragraphElement.linkActiveFormat = tlfElement;",
            "spanContent.push(\"styled\");",
            "var linkElement:LinkElement = new LinkElement();",
            "linkElement.href = \"http://example.com\";",
            "tlfElement.color = \"#AA0000\";",
            "linkElement.linkActiveFormat = tlfElement;",
            "linkContent.push(\"\\n            link text\\n          \");",
            "var tcyElement:TCYElement = new TCYElement();",
            "tcyElement.linkActiveFormat = tlfElement;",
            "tcyContent.push(\"\\n            vertical\\n          \");",
        ],
    );
}

#[test]
fn root_link_format_assigns_textflow_after_content() {
    // RichText root properties generate AFTER the content
    // assignment and target textFlow (`:919-922,953-958`),
    // probed against the reference keep-generated output.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText width=\"100\" height=\"20\"><linkNormalFormat><TextLayoutFormat color=\"#FF0000\" fontWeight=\"bold\"/></linkNormalFormat><content><div><p>x</p></div></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xr");
    assert_order(
        &wrapper.source,
        &[
            "textElement.content = textContent;",
            "var tlfElement:TextLayoutFormat = new TextLayoutFormat();",
            "tlfElement.color = \"#FF0000\";",
            "textElement.textFlow.linkNormalFormat = tlfElement;",
        ],
    );
}

#[test]
fn tlf_leaf_attrs_assign_directly_quoted() {
    // TextLayoutFormat attributes classify through the ATE type
    // table (FlexFXG2SWFTranscoder.java:1026-1047): leaf format
    // properties assign directly, quoted even when numeric
    // (reference-probed: fontSize/backgroundAlpha/trackingLeft
    // all quoted). Paragraph-format attrs on a TLF node emit
    // nothing (no such property generation path in the port's
    // leaf classification).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText width=\"100\" height=\"20\"><content><div><p><linkNormalFormat><TextLayoutFormat fontSize=\"20\" backgroundAlpha=\"0.5\" trackingLeft=\"2\" paragraphSpaceBefore=\"7\"/></linkNormalFormat><span>x</span></p></div></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xt");
    assert_order(
        &wrapper.source,
        &[
            "tlfElement.fontSize = \"20\";",
            "tlfElement.backgroundAlpha = \"0.5\";",
            "tlfElement.trackingLeft = \"2\";",
            "paragraphElement.linkNormalFormat = tlfElement;",
        ],
    );
    assert!(
        !wrapper.source.contains("paragraphSpaceBefore"),
        "paragraph attr on TLF must not emit:\n{}",
        wrapper.source
    );
}

#[test]
fn img_and_blendmode_roots_gate_generation() {
    let img_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><span><img source=\"a.png\"/></span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers(img_view.as_bytes(), "fxg.views", "xi").is_empty());
    let blend_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText blendMode=\"multiply\"><content><p><span>t</span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers(blend_view.as_bytes(), "fxg.views", "xb").is_empty());
}
