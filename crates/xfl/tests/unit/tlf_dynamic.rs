//! TLF field-attr conversion pins (follow-ups 67-69):
//! textDecoration cascade and dynamic-policy field
//! mapping over the landed static subset.

use super::text_run::{tlf_element, tlf_element_node};

/// Rule: TLF `textDecoration` (SDK `TextDecoration`:
/// none/underline) cascades like other char attrs:
/// underline carries as the classic `underline` run
/// attr, none is a no-op, other values gate at parse.
#[test]
fn tlf_text_decoration_cascades_to_underline_attr() {
    let element = tlf_element(
        "tlf-decoration-underline",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span textDecoration="underline">Hi</span></p>"#,
    );
    let text = element.text.expect("underline TLF converts");
    assert_eq!(
        text.runs[0].raw_attrs.get("underline").map(String::as_str),
        Some("true")
    );

    let element = tlf_element(
        "tlf-decoration-none",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span textDecoration="none">Hi</span></p>"#,
    );
    let text = element.text.expect("none TLF converts");
    assert!(!text.runs[0].raw_attrs.contains_key("underline"));

    let element = tlf_element(
        "tlf-decoration-invalid",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span textDecoration="blink">Hi</span></p>"#,
    );
    assert!(element.text.is_none(), "unknown decoration gates");
}

/// Rule: TLF readSelect (SDK `EditingMode`) converts
/// to a dynamic classic display field; multiline
/// carries as classic `lineType`, variableName and
/// maxChars carry as classic field attrs. readWrite
/// converts to the dynamic input form (follow-up 70;
/// follow-up 69 gated it pending an input path).
/// Malformed maxChars gates at parse.
#[test]
fn tlf_dynamic_policies_convert_with_field_attrs() {
    // readWrite converts to the dynamic input form
    // (editable; follow-up 70 lands the input path).
    let element = tlf_element(
        "tlf-dyn-rw",
        r#"type="Point" editPolicy="readWrite" multiline="true" maxChars="7""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    let rw = element.text.expect("readWrite TLF converts to input form");
    assert!(rw.dynamic, "readWrite is dynamic");
    assert_eq!(
        rw.raw_attrs.get("maxCharacters").map(String::as_str),
        Some("7")
    );

    // readSelect + multiline + variableName + maxChars.
    let element = tlf_element_node(
        "tlf-dyn-rs-field",
        r#"variableName="myVar""#,
        r#"type="Point" editPolicy="readSelect" multiline="true" maxChars="7""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    let text = element.text.expect("readSelect TLF converts");
    assert!(text.dynamic, "readSelect is a dynamic field");
    assert_eq!(
        text.raw_attrs.get("lineType").map(String::as_str),
        Some("multiline")
    );
    assert_eq!(
        text.raw_attrs.get("variableName").map(String::as_str),
        Some("myVar")
    );
    assert_eq!(
        text.raw_attrs.get("maxCharacters").map(String::as_str),
        Some("7")
    );

    // readSelect converts dynamic without lineType.
    let element = tlf_element(
        "tlf-dyn-rs",
        r#"type="Point" editPolicy="readSelect""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    let text = element.text.expect("readSelect TLF converts");
    assert!(text.dynamic, "readSelect is a dynamic field");
    assert!(!text.raw_attrs.contains_key("lineType"));

    // readOnly stays static (landed path).
    let element = tlf_element(
        "tlf-dyn-ro",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r"<p><span>Hi</span></p>",
    );
    assert!(!element.text.expect("readOnly converts").dynamic);

    // Malformed maxChars gates at parse.
    for (name, max) in [
        ("tlf-dyn-max-neg", "-1"),
        ("tlf-dyn-max-word", "abc"),
        ("tlf-dyn-max-big", "70000"),
    ] {
        let element = tlf_element(
            name,
            &format!(r#"type="Point" editPolicy="readSelect" maxChars="{max}""#),
            "",
            r"<p><span>Hi</span></p>",
        );
        assert!(element.text.is_none(), "{name} gates");
    }
}

#[test]
fn tlf_readwrite_tofit_still_gates() {
    // Dynamic conversion must not bypass the wrapping
    // gate: readWrite + lineBreak="toFit" gates.
    let element = tlf_element(
        "tlf-dyn-rw-tofit",
        r#"type="Point" editPolicy="readWrite""#,
        r#"lineBreak="toFit""#,
        r"<p><span>Hi</span></p>",
    );
    assert!(element.text.is_none(), "readWrite toFit gates");
}

/// Rule: TLF `<a>` inlines (SDK TextLayoutImporter
/// maps "a" → LinkElement; href/target string props)
/// wrap spans: cascade identical inside the anchor
/// (format attrs on <a> overlay between paragraph and
/// span), runs carry classic url/target raw attrs.
/// Non-span children, nested anchors, direct text and
/// unknown attrs gate.
#[test]
fn tlf_link_inlines_convert_with_cascade() {
    let element = tlf_element(
        "tlf-link-basic",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><span>Hi </span><a href="http://x" target="_blank"><span>Yo</span></a></p>"#,
    );
    let text = element.text.expect("link TLF converts");
    assert_eq!(text.runs.len(), 2);
    assert!(!text.runs[0].raw_attrs.contains_key("url"));
    assert_eq!(
        text.runs[1].raw_attrs.get("url").map(String::as_str),
        Some("http://x")
    );
    assert_eq!(
        text.runs[1].raw_attrs.get("target").map(String::as_str),
        Some("_blank")
    );

    // Format attrs on <a> cascade between p and span.
    let element = tlf_element(
        "tlf-link-format",
        r#"type="Point" editPolicy="readOnly""#,
        "",
        r#"<p><a href="http://x" fontWeight="bold"><span>Yo</span></a></p>"#,
    );
    let text = element.text.expect("link format converts");
    assert_eq!(
        text.runs[0].raw_attrs.get("bold").map(String::as_str),
        Some("true")
    );
    assert!(
        text.runs[0].paragraph_start,
        "anchor-first run stamps paragraph"
    );

    // Dynamic policy carries the same conversion.
    let element = tlf_element(
        "tlf-link-dyn",
        r#"type="Point" editPolicy="readSelect""#,
        "",
        r#"<p><a href="http://x"><span>Yo</span></a></p>"#,
    );
    let text = element.text.expect("dynamic link converts");
    assert!(text.dynamic);
    assert_eq!(
        text.runs[0].raw_attrs.get("url").map(String::as_str),
        Some("http://x")
    );
}

#[test]
fn tlf_link_malformed_forms_gate() {
    let cases: [(&str, &str); 5] = [
        (
            "tlf-link-img",
            r#"<p><a href="http://x"><img source="i.png"/></a></p>"#,
        ),
        (
            "tlf-link-nested",
            r#"<p><a href="http://x"><a href="http://y"><span>Yo</span></a></a></p>"#,
        ),
        ("tlf-link-text", r#"<p><a href="http://x">Yo</a></p>"#),
        (
            "tlf-link-attr",
            r#"<p><a href="http://x" onclick="evil()"><span>Yo</span></a></p>"#,
        ),
        ("tlf-link-empty", r#"<p><a href="http://x"></a></p>"#),
    ];
    for (name, flow) in cases {
        let element = tlf_element(name, r#"type="Point" editPolicy="readOnly""#, "", flow);
        assert!(element.text.is_none(), "{name} gates");
    }
}

#[test]
fn tlf_img_tab_inlines_gate() {
    // img (InlineGraphicElement) and tab (TabElement)
    // inlines have no classic equivalent in landed
    // machinery (inventory follow-up 73): both gate,
    // as do tabStops-carrying paragraphs and the
    // nonexistent "fea" element name.
    let cases: [(&str, &str, &str); 4] = [
        (
            "tlf-img-gate",
            "",
            r#"<p><span>Hi</span><img source="i.png" width="10" height="10"/></p>"#,
        ),
        ("tlf-tab-gate", "", r"<p><span>Hi</span><tab/></p>"),
        (
            "tlf-tabstops-gate",
            "",
            r#"<p tabStops="100"><span>Hi</span></p>"#,
        ),
        ("tlf-fea-gate", "", r"<p><fea><span>Hi</span></fea></p>"),
    ];
    for (name, flow_attrs, flow) in cases {
        let element = tlf_element(
            name,
            r#"type="Point" editPolicy="readOnly""#,
            flow_attrs,
            flow,
        );
        assert!(element.text.is_none(), "{name} gates");
    }
}
