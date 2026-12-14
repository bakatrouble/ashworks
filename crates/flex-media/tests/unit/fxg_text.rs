//! FXG text wrapper generation tests (slice G): seeded
//! `fxg_text_wrappers_with_seed` output pinned against the
//! reference `FlexFXG2SWFTranscoder.flexText` generation
//! (keep-generated fxg-14/19/23 + crafted graphic-attr probe).

use flex_media::{
    AdvancedKind, FxgMapping, FxgPiece, FxgTarget, fxg_text_wrappers_with_seed, fxg_to_swf,
    fxg_to_swf_with_class, transcode_fxg,
};

const FXG14: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><RichText color=\"#112233\" fontSize=\"14\"><content><p><span>Rich </span></p><div><p><span>block</span></p></div></content></RichText></Graphic>";
const FXG19: &str = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\"><RichText blockProgression=\"rl\" direction=\"ltr\" justificationRule=\"space\" leadingModel=\"auto\" textAlign=\"center\"><content><p textAlign=\"justify\"><span fontStyle=\"italic\">Hi </span><a href=\"http://example.com\">link</a><tcy>12</tcy><br/><tab/>x</p></content></RichText></Graphic>";

fn only_wrapper(view: &str, class: &str) -> flex_media::FxgTextWrapper {
    let wrappers = fxg_text_wrappers_with_seed(view.as_bytes(), "fxg.views", class, 42);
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
    // JavaRandom(seed 42) first nextInt is -1170105035; the
    // negative sign renders as '_' (createUniqueName).
    assert_eq!(wrapper.class_name, "x14_Text_1170105035");
    assert_eq!(wrapper.qualified_name, "fxg.views.x14_Text_1170105035");
    // Reference generated-unit naming uses path separators
    // (link-report staged evidence fxg-14/19/23).
    assert_eq!(wrapper.unit_name, "fxg/views/x14_Text_1170105035.as");
    let s = &wrapper.source;
    assert!(s.starts_with("package fxg.views\n{\n\nimport flash.events.Event;\n"));
    assert!(s.contains("public class x14_Text_1170105035 extends SpriteVisualElement\n"));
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
fn fxg19_styles_hashmap_order_and_inline_kinds() {
    let wrapper = only_wrapper(FXG19, "x19");
    assert_order(
        &wrapper.source,
        &[
            // HashMap(4) bucket order, not document order.
            "textElement.setStyle(\"justificationRule\", \"space\");",
            "textElement.setStyle(\"leadingModel\", \"auto\");",
            "textElement.setStyle(\"textAlign\", \"center\");",
            "textElement.setStyle(\"blockProgression\", \"rl\");",
            "textElement.setStyle(\"direction\", \"ltr\");",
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
    // Crafted probe (reference-pinned): x/y/width/height/alpha/
    // visible assign directly (unquoted), id quoted, fontSize a
    // style — all in HashMap(4) order.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText x=\"5\" y=\"6\" width=\"70\" height=\"80\" alpha=\"0.5\" visible=\"true\" id=\"foo\" fontSize=\"12\"><content><p><span>T</span></p></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xp");
    assert_order(
        &wrapper.source,
        &[
            "textElement.visible = true;",
            "textElement.alpha = 0.5;",
            "textElement.x = 5;",
            "textElement.width = 70;",
            "textElement.y = 6;",
            "textElement.setStyle(\"fontSize\", \"12\");",
            "textElement.id = \"foo\";",
            "textElement.height = 80;",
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
fn advanced_mask_classes_generate_for_luminosity_masks() {
    // Java FlexFXG2SWFTranscoder.mask (`:239-287`) generates a
    // `<class>_Mask<draw>` ShaderFilter class and (via
    // graphicContentNode `:298-318`) a `<class>_Maskee<draw>` class.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><Group maskType=\"luminosity\"><mask><Group><Ellipse width=\"30\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill></Ellipse></Group></mask><Rect width=\"30\" height=\"30\"><fill><SolidColor color=\"#333333\"/></fill></Rect></Group></Graphic>";
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "xl").expect("emit");
    let maskee = out
        .advanced_classes
        .iter()
        .find(|c| c.kind == AdvancedKind::Maskee)
        .expect("maskee class");
    let mask = out
        .advanced_classes
        .iter()
        .find(|c| c.kind == AdvancedKind::Mask)
        .expect("mask class");
    assert!(maskee.qualified_name.starts_with("fxg.views.xl_Maskee"));
    assert!(maskee.source.contains("this.mask = this.getChildAt"));
    assert!(mask.qualified_name.starts_with("fxg.views.xl_Mask"));
    assert!(mask.source.contains("LuminosityMaskShader"));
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
fn richtext_xy_offset_places_group_in_twips() {
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText x=\"5\" y=\"7.5\"><content><p><span>t</span></p></content></RichText></Graphic>";
    let out = fxg_to_swf_with_class(view.as_bytes(), 1, &[], "fxg.views", "xr").expect("emit");
    assert_eq!(out.main.placements.len(), 1);
    let m = &out.main.placements[0].matrix;
    assert_eq!((m.tx.get(), m.ty.get()), (100, 150));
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
fn link_format_properties_generate_tlf_element_after_content() {
    // Java DivNode.addTextProperty (DivNode.java:84-143) treats
    // <linkNormalFormat>/<linkHoverFormat>/<linkActiveFormat> as
    // complex properties; generateProperties (FlexFXG2SWFTranscoder.java:
    // 936-968) emits a TextLayoutFormat var and assigns
    // `<var>.link*Format` after mxmlChildren is set.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><div><linkNormalFormat color=\"#0000CC\" textDecoration=\"none\"/><p><span>FXG</span></p></div></content></RichText></Graphic>";
    let s = only_wrapper(view, "xf").source;
    assert_order(
        &s,
        &[
            "var tlfElement:TextLayoutFormat = new TextLayoutFormat();",
            "tlfElement.color = \"#0000CC\";",
            "tlfElement.textDecoration = \"none\";",
            "divElement1.linkNormalFormat = tlfElement;",
            "divElement1.mxmlChildren = divContent1;",
        ],
    );
    // The complex-property element is not pushed as a child.
    assert!(!s.contains("divContent1.push(tlfElement)"), "{s}");
}

#[test]
fn whitespace_text_nodes_between_children_are_preserved() {
    // Java CDATA nodes carry the source whitespace (FXG2SWFTranscoder
    // generateTextVariable:842-847 pushes formatString(text)). The
    // reference keep-generated output pins the literal newlines.
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><span>A</span> B</p></content></RichText></Graphic>";
    let s = only_wrapper(view, "xw").source;
    assert!(s.contains("spanContent.push(\"A\")"), "{s}");
    assert!(s.contains("paragraphContent.push(\" B\")"), "{s}");
}

#[test]
fn img_and_blendmode_roots_gate_generation() {
    let img_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><span><img source=\"a.png\"/></span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers_with_seed(img_view.as_bytes(), "fxg.views", "xi", 42).is_empty());
    // PixelBender blend on the root gates text AS generation (Java
    // hasAdvancedGraphics, FlexFXG2SWFTranscoder.java:350-366):
    // colorDodge is advanced; multiply is a plain SWF PO3 blend byte.
    let blend_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText blendMode=\"colorDodge\"><content><p><span>t</span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers_with_seed(blend_view.as_bytes(), "fxg.views", "xb", 42).is_empty());
    let simple_blend = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText blendMode=\"difference\"><content><p><span>t</span></p></content></RichText></Graphic>";
    let wrapper = only_wrapper(simple_blend, "xd");
    // Ordinary blends do not gate generation; the PO3 byte (not AS3)
    // carries the mode (FlexFXG2SWFTranscoder.java:575,641-655).
    assert!(
        wrapper.source.contains("textElement.content = textContent"),
        "{}",
        wrapper.source
    );
}
