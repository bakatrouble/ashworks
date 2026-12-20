//! Text-run attribute parsing, exercised with synthetic XFL documents.
//!
//! The document builder emits exactly the attributes supplied by each test
//! case, and every assertion compares the parsed model against those same
//! values. The expectation is therefore derived from a stated rule (the
//! parser round-trips each declared attribute) and holds for any text run of
//! this class, rather than being a copy of one fixture's output.

use flex_xfl::{ElementKind, TextData, XflPackage};

use crate::xfl::{scratch, write_zip};

/// One synthetic text element and its single text run. Every field is an
/// input token; the optional fields are omitted from the XML when `None`.
struct TextCase<'a> {
    tag: &'a str,
    width: &'a str,
    height: &'a str,
    selectable: &'a str,
    line_type: &'a str,
    characters: &'a str,
    alias_text: &'a str,
    bitmap_size: &'a str,
    face: &'a str,
    fill_color: &'a str,
    size: Option<&'a str>,
    alignment: Option<&'a str>,
    line_spacing: Option<&'a str>,
}

fn optional_attr(name: &str, value: Option<&str>) -> String {
    value.map_or_else(String::new, |v| format!(" {name}=\"{v}\""))
}

fn text_doc(c: &TextCase<'_>) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <{tag} width="{w}" height="{h}" isSelectable="{sel}" lineType="{lt}">
     <textRuns><DOMTextRun>
      <characters>{chars}</characters>
      <textAttrs><DOMTextAttrs aliasText="{alias}" bitmapSize="{bs}" face="{face}" fillColor="{fc}"{size}{align}{spacing}/></textAttrs>
     </DOMTextRun></textRuns>
    </{tag}>
   </elements></DOMFrame>
  </frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#,
        tag = c.tag,
        w = c.width,
        h = c.height,
        sel = c.selectable,
        lt = c.line_type,
        chars = c.characters,
        alias = c.alias_text,
        bs = c.bitmap_size,
        face = c.face,
        fc = c.fill_color,
        size = optional_attr("size", c.size),
        align = optional_attr("alignment", c.alignment),
        spacing = optional_attr("lineSpacing", c.line_spacing),
    )
}

/// The rule for numeric attributes: the model holds the parsed value of
/// the injected token. Deriving the expectation from that token keeps bare
/// numbers out of the assertions.
fn number(token: &str) -> f64 {
    token
        .parse()
        .unwrap_or_else(|e| panic!("{token} is a number: {e}"))
}

fn parse_single_text(name: &str, doc: &str) -> TextData {
    let dir = scratch(name);
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    let elements = &parsed.timelines[0].layers[0].frames[0].elements;
    assert_eq!(elements.len(), 1, "one synthetic text element");
    elements[0].text.clone().expect("text element")
}

/// Rule: `bitmapSize` and `size` are distinct attributes. Injecting two
/// different values makes the assertion fail if the parser conflates them.
#[test]
fn dynamic_text_run_roundtrips_declared_attrs() {
    let input = TextCase {
        tag: "DOMDynamicText",
        width: "61.25",
        height: "9.5",
        selectable: "true",
        line_type: "single",
        characters: "typed",
        alias_text: "true",
        bitmap_size: "360",
        face: "MarkerFelt",
        fill_color: "#123456",
        size: None,
        alignment: None,
        line_spacing: None,
    };
    let text = parse_single_text("text-run-dynamic", &text_doc(&input));
    assert!(text.dynamic);
    assert!(!text.input, "display dynamic is not input");
    assert_eq!(
        (text.width, text.height),
        (number(input.width), number(input.height))
    );
    assert_eq!(
        text.raw_attrs.get("isSelectable").map(String::as_str),
        Some(input.selectable)
    );
    assert_eq!(
        text.raw_attrs.get("lineType").map(String::as_str),
        Some(input.line_type)
    );
    assert_eq!(text.runs.len(), 1);
    let run = &text.runs[0];
    assert_eq!(run.characters, input.characters);
    assert_eq!(run.face.as_deref(), Some(input.face));
    assert_eq!(run.size, input.size.map(number));
    assert_eq!(run.bitmap_size, Some(number(input.bitmap_size)));
    assert_eq!(run.fill_color.as_deref(), Some(input.fill_color));
    assert_eq!(
        run.raw_attrs.get("aliasText").map(String::as_str),
        Some(input.alias_text)
    );
}

/// Rule: a static run keeps its declared size, alignment and line spacing,
/// and `bitmapSize` remains independent of `size`.
#[test]
fn static_text_run_roundtrips_declared_attrs() {
    let input = TextCase {
        tag: "DOMStaticText",
        width: "80",
        height: "12.5",
        selectable: "false",
        line_type: "multiline",
        characters: "saved",
        alias_text: "false",
        bitmap_size: "180",
        face: "CourierNew",
        fill_color: "#ABCDEF",
        size: Some("21"),
        alignment: Some("right"),
        line_spacing: Some("-7.5"),
    };
    let text = parse_single_text("text-run-static", &text_doc(&input));
    assert!(!text.dynamic);
    assert_eq!(text.runs.len(), 1);
    let run = &text.runs[0];
    assert_eq!(run.characters, input.characters);
    assert_eq!(run.face.as_deref(), Some(input.face));
    assert_eq!(run.size, input.size.map(number));
    assert_eq!(run.bitmap_size, Some(number(input.bitmap_size)));
    assert_eq!(run.alignment.as_deref(), input.alignment);
    assert_eq!(run.line_spacing, input.line_spacing.map(number));
}

pub(super) fn tlf_element(
    name: &str,
    object_attrs: &str,
    flow_attrs: &str,
    flow: &str,
) -> flex_xfl::TimelineElement {
    tlf_element_node(name, "", object_attrs, flow_attrs, flow)
}

pub(super) fn tlf_element_node(
    name: &str,
    node_attrs: &str,
    object_attrs: &str,
    flow_attrs: &str,
    flow: &str,
) -> flex_xfl::TimelineElement {
    let doc = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMTLFText left="0" top="0" right="1600" bottom="400" {node_attrs}>
     <tlfFonts><TLFFont platformName="Times New Roman" psName="TimesNewRoman"/></tlfFonts>
     <markup><tlfTextObject {object_attrs}><TextFlow xmlns="http://ns.adobe.com/textLayout/2008" fontFamily="Times New Roman" fontSize="12" {flow_attrs}>{flow}</TextFlow></tlfTextObject></markup>
    </DOMTLFText>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#
    );
    let dir = scratch(name);
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    parsed.timelines[0].layers[0].frames[0].elements[0].clone()
}

/// Rule: the evidenced static TLF subset (Point,
/// readOnly, plain p/span) converts to classic runs:
/// cascade-resolved attrs, paragraph_start on each
/// paragraph's first run, twip bounds to px size.
#[test]
fn tlf_text_parses_static_subset() {
    let element = tlf_element(
        "tlf-subset",
        r#"type="Point" editPolicy="readOnly""#,
        r#"lineBreak="explicit""#,
        r##"<p textAlign="justify" textIndent="10"><span>AB</span><span fontWeight="bold" color="#FF0000">CD</span></p>"##,
    );
    assert_eq!(element.kind, ElementKind::Text);
    let text = element.text.expect("subset converts");
    assert!(!text.dynamic);
    assert_eq!((text.width, text.height), (80.0, 20.0));
    assert_eq!(text.runs.len(), 2);
    let (first, second) = (&text.runs[0], &text.runs[1]);
    assert_eq!(first.characters, "AB");
    assert_eq!(first.face.as_deref(), Some("Times New Roman"));
    assert_eq!(first.size, Some(12.0));
    assert_eq!(first.alignment.as_deref(), Some("justify"));
    assert!(first.paragraph_start);
    assert_eq!(
        first.raw_attrs.get("indent").map(String::as_str),
        Some("10")
    );
    assert_eq!(second.characters, "CD");
    assert_eq!(second.fill_color.as_deref(), Some("#FF0000"));
    assert_eq!(
        second.raw_attrs.get("bold").map(String::as_str),
        Some("true")
    );
    assert!(!second.paragraph_start);
}

/// Rule: TLF forms outside the evidenced subset gate at
/// parse (no text payload): Paragraph-type wrapping,
/// unknown edit policy, non-span/br elements, unresolved
/// font families, unsupported span attributes.
#[test]
fn tlf_text_outside_subset_gates() {
    let cases: [(&str, &str, &str, &str); 9] = [
        (
            "tlf-gate-para",
            r#"type="Paragraph""#,
            "",
            r"<p><span>Hi</span></p>",
        ),
        (
            "tlf-gate-policy-watch",
            r#"type="Point" editPolicy="readWriteWatch""#,
            "",
            r"<p><span>Hi</span></p>",
        ),
        (
            "tlf-gate-link",
            r#"type="Point""#,
            "",
            r#"<p><link href="http://x"><span>Hi</span></link></p>"#,
        ),
        (
            "tlf-gate-family",
            r#"type="Point""#,
            "",
            r#"<p><span fontFamily="Missing">Hi</span></p>"#,
        ),
        (
            "tlf-gate-attr",
            r#"type="Point""#,
            "",
            r#"<p><span letterSpacing="2">Hi</span></p>"#,
        ),
        (
            "tlf-gate-unknown",
            r#"type="Point" blockProgression="tb""#,
            "",
            r"<p><span>Hi</span></p>",
        ),
        (
            "tlf-gate-multiplier",
            r#"type="Point" alphaMultiplier="0.5""#,
            "",
            r"<p><span>Hi</span></p>",
        ),
        (
            "tlf-gate-tofit-para",
            r#"type="Paragraph" multiline="true""#,
            r#"lineBreak="toFit""#,
            r"<p><span>Hi</span></p>",
        ),
        (
            "tlf-gate-tofit-point",
            r#"type="Point""#,
            r#"lineBreak="toFit""#,
            r"<p><span>Hi</span></p>",
        ),
    ];
    for (name, object_attrs, flow_attrs, flow) in cases {
        let element = tlf_element(name, object_attrs, flow_attrs, flow);
        assert_eq!(element.kind, ElementKind::Text, "{name}");
        assert!(element.text.is_none(), "{name} gates at parse");
    }
}

/// Rule: `DOMInputText` is a text element (dynamic
/// input form), not an unknown element: kind parses as
/// Text with a payload (FFDec exports editable SWF
/// fields as DOMInputText).
#[test]
fn input_text_element_parses_as_text() {
    let input = TextCase {
        tag: "DOMInputText",
        width: "61.25",
        height: "9.5",
        selectable: "true",
        line_type: "multiline",
        characters: "typed",
        alias_text: "true",
        bitmap_size: "360",
        face: "MarkerFelt",
        fill_color: "#123456",
        size: None,
        alignment: None,
        line_spacing: None,
    };
    let dir = scratch("text-run-input-kind");
    let path = write_zip(&dir, &[("DOMDocument.xml", text_doc(&input).as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    let element = &parsed.timelines[0].layers[0].frames[0].elements[0];
    assert_eq!(element.kind, ElementKind::Text, "DOMInputText is text");
    let text = element.text.as_ref().expect("input payload");
    assert!(text.dynamic, "input text is dynamic");
    assert!(text.input, "DOMInputText is the editable input form");
    assert_eq!(
        text.raw_attrs.get("lineType").map(String::as_str),
        Some("multiline")
    );
}
