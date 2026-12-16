//! FXG RichText img embed generation tests (FLEX-31):
//! InlineGraphicElement vars + [Embed] class-buffer vars
//! (FlexFXG2SWFTranscoder.java:987-1018,636-637), probed
//! against reference keep-generated output.

use flex_media::fxg_text_wrappers;

fn only_wrapper(view: &str, class: &str) -> flex_media::FxgTextWrapper {
    let wrappers = fxg_text_wrappers(view.as_bytes(), "fxg.views", class);
    assert_eq!(wrappers.len(), 1, "wrappers: {wrappers:?}");
    wrappers.into_iter().next().unwrap()
}

fn assert_order(source: &str, needles: &[&str]) {
    let mut at = 0usize;
    for needle in needles {
        let found = source[at..].find(needle).unwrap_or_else(|| {
            panic!(
                "{needle:?} missing after offset {at}:
{source}"
            )
        });
        at += found + needle.len();
    }
}

#[test]
fn blendmode_root_gates_generation() {
    let blend_view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText blendMode=\"multiply\"><content><p><span>t</span></p></content></RichText></Graphic>";
    assert!(fxg_text_wrappers(blend_view.as_bytes(), "fxg.views", "xb").is_empty());
}

#[test]
fn img_embed_generates_inline_graphic_and_embed_var() {
    // Java img hack (FlexFXG2SWFTranscoder.java:988-1018):
    // InlineGraphicElement var, source assignment from the
    // [Embed] class var before other attrs (width/height quoted,
    // reference-probed), class var spliced after createText()
    // (:636-637). Bare relative sources embed too (parseSource
    // passthrough, FXG2SWFTranscoder.java:1494-1518).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><span>before <img source=\"a.png\" width=\"10\" height=\"10\"/></span></p></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xi");
    assert_order(
        &wrapper.source,
        &[
            "var imgElement:InlineGraphicElement = new InlineGraphicElement();",
            "imgElement.source = img0;",
            "imgElement.width = \"10\";",
            "imgElement.height = \"10\";",
            "spanContent.push(imgElement);",
            "addEventListener(Event.ADDED_TO_STAGE, addHandler);",
            "[Embed(source=\"a.png\")]",
            "private static var img0:Class;",
            "override public function set moduleFactory(factory:IFlexModuleFactory):void",
        ],
    );
}

#[test]
fn img_at_embed_form_unwraps_and_normalizes_source() {
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><p><img source=\"@Embed('img\\dot.png')\" width=\"10\" height=\"10\"/></p></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xj");
    assert!(
        wrapper.source.contains("[Embed(source=\"img/dot.png\")]"),
        "{}",
        wrapper.source
    );
}

#[test]
fn img_without_source_generates_no_embed_var() {
    // Missing source: no embed var, no source assignment; the
    // element still generates (reference-probed exit 0).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><div><p><img width=\"10\" height=\"10\"/></p></div></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xk");
    assert!(!wrapper.source.contains("[Embed"), "{}", wrapper.source);
    assert!(
        !wrapper.source.contains(".source = img"),
        "{}",
        wrapper.source
    );
    assert!(wrapper.source.contains("imgElement.width = \"10\";"));
}

#[test]
fn img_two_embeds_get_distinct_vars() {
    // Reusable imgElement var (declared once), distinct embed
    // class vars per img (deterministic phase-out of the
    // reference Random draws).
    let view = "<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\"><RichText><content><div><p><img source=\"a.png\" width=\"10\" height=\"10\"/><img source=\"b.png\" width=\"20\" height=\"20\"/></p></div></content></RichText></Graphic>";
    let wrapper = only_wrapper(view, "xl");
    assert_order(
        &wrapper.source,
        &[
            "var imgElement:InlineGraphicElement = new InlineGraphicElement();",
            "imgElement.source = img0;",
            "paragraphContent.push(imgElement);",
            "imgElement = new InlineGraphicElement();",
            "imgElement.source = img1;",
            "paragraphContent.push(imgElement);",
            "private static var img0:Class;",
            "private static var img1:Class;",
        ],
    );
}
