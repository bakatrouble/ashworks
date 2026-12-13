//! FXG text wrapper generation tests (slice G): seeded
//! `fxg_text_wrappers_with_seed` output pinned against the
//! reference `FlexFXG2SWFTranscoder.flexText` generation
//! (keep-generated fxg-14/19/23 + crafted graphic-attr probe).

use flex_media::{
    FxgMapping, fxg_text_wrappers_with_seed, fxg_to_swf, fxg_to_swf_with_class, transcode_fxg,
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
fn img_and_blendmode_roots_gate_generation() {
    let img_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><span><img source=\"a.png\"/></span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers_with_seed(img_view.as_bytes(), "fxg.views", "xi", 42).is_empty());
    let blend_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText blendMode=\"multiply\"><content><p><span>t</span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers_with_seed(blend_view.as_bytes(), "fxg.views", "xb", 42).is_empty());
}
