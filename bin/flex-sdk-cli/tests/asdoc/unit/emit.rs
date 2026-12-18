//! Emitter tests: `toplevel.xml` reference shapes, JSON model,
//! HTML pages.

use flex_sdk_cli::asdoc::extract_as::extract_source;
use flex_sdk_cli::asdoc::html::{HtmlOptions, emit_html};
use flex_sdk_cli::asdoc::json::emit_json;
use flex_sdk_cli::asdoc::model::Document;
use flex_sdk_cli::asdoc::xml::emit_toplevel_xml;

fn widget_document() -> Document {
    let path = crate::fixture("widget/com/example/Widget.as");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = asc_frontend::parser::parse(&src).unwrap();
    extract_source(&src, &path.display().to_string(), &program)
}

fn mxml_document() -> Document {
    let path = crate::fixture("mxml/Comp.mxml");
    let src = std::fs::read_to_string(&path).unwrap();
    flex_sdk_cli::asdoc::extract_mxml::extract_mxml(&src, &path.display().to_string())
        .unwrap()
        .0
}

#[test]
fn toplevel_xml_type_records() {
    let xml = emit_toplevel_xml(&widget_document());
    assert!(xml.starts_with("<asdoc>\n"));
    assert!(xml.contains("<packageRec name='com.example.null' fullname='com.example.null'>"));
    assert!(xml.contains("<classRec name='Widget' fullname='com.example:Widget'"));
    assert!(xml.contains("baseclass='com.example:Base'"));
    assert!(xml.contains("interfaces='com.example:Widgetable'"));
    assert!(xml.contains("isFinal='true'"));
    assert!(xml.contains("<interfaceRec name='Widgetable' fullname='com.example:Widgetable'"));
    assert!(xml.contains("baseClasses='com.example:BaseIface'"));
}

#[test]
fn toplevel_xml_member_records() {
    let xml = emit_toplevel_xml(&widget_document());
    assert!(xml.contains(
        "<method name='doIt' fullname='com.example:Widget/doIt' isStatic='false' isFinal='false' isOverride='false' param_names='n;rest;more' param_types='int;String;restParam' param_defaults='undefined;hi;undefined' result_type='int'>"
    ));
    assert!(xml.contains("<description><![CDATA[A widget thing.]]></description>"));
    assert!(xml.contains("<param><![CDATA[n the count]]></param>"));
    assert!(xml.contains("<return><![CDATA[the total]]></return>"));
    assert!(xml.contains("fullname='com.example:Widget/protected:helper'"));
    assert!(xml.contains("fullname='com.example:Widget/private:secret'"));
    assert!(xml.contains("fullname='com.example:Widget/com.example:plain'"));
    assert!(xml.contains("fullname='com.example:Widget/label/get'"));
    assert!(xml.contains(
        "<field name='MAX' fullname='com.example:Widget/MAX' type='int' isStatic='true' isConst='true' defaultValue='1'>"
    ));
    assert!(xml.contains("defaultValue='hello'"));
    assert!(xml.contains("<private><![CDATA[]]></private>"));
    assert!(xml.ends_with("</asdoc>\n"));
}

#[test]
fn toplevel_xml_escapes_cdata_breakout() {
    let src = "package p { /** evil ]]> text */ public class C {} }";
    let program = asc_frontend::parser::parse(src).unwrap();
    let doc = extract_source(src, "evil.as", &program);
    let xml = emit_toplevel_xml(&doc);
    assert!(!xml.contains("<![CDATA[evil ]]>"));
    assert!(xml.contains("]]]]><![CDATA[>"));
}

/// DOM-normalized shape of the genco-rendered `toplevel.xml`:
/// the whole document parses, record elements carry the
/// reference-probed attribute values (entity-decoded), and
/// descriptions/tags ride as CDATA. Spelling deltas from the
/// genco migration (trailing-space normalization, `"`/`\t`/
/// newline attribute escaping) are invisible at this level —
/// see `docs/workflow/asdoc-gencode.md`.
#[test]
fn toplevel_xml_dom_shape_matches_reference_records() {
    use std::collections::BTreeMap;

    use quick_xml::Reader;
    use quick_xml::events::Event;

    let xml = emit_toplevel_xml(&widget_document());
    let mut reader = Reader::from_str(&xml);
    let mut starts: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut cdata_texts: Vec<String> = Vec::new();
    loop {
        match reader.read_event().expect("well-formed toplevel.xml") {
            Event::Start(e) | Event::Empty(e) => {
                let attrs: BTreeMap<String, String> = e
                    .attributes()
                    .flatten()
                    .map(|a| {
                        (
                            a.key.as_ref().to_owned(),
                            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map_or_else(|_| String::new(), std::borrow::Cow::into_owned),
                        )
                    })
                    .collect();
                starts.push((e.name().as_ref().to_owned(), attrs));
            }
            Event::CData(e) => {
                cdata_texts.push(e.as_ref().to_owned());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let find = |name: &str, key: &str, value: &str| {
        starts
            .iter()
            .any(|(n, attrs)| n == name && attrs.get(key).map(String::as_str) == Some(value))
    };
    assert!(find("packageRec", "name", "com.example.null"), "{starts:?}");
    assert!(
        find("classRec", "fullname", "com.example:Widget"),
        "{starts:?}"
    );
    assert!(
        find("classRec", "baseclass", "com.example:Base"),
        "{starts:?}"
    );
    assert!(
        find("classRec", "interfaces", "com.example:Widgetable"),
        "{starts:?}"
    );
    assert!(find("classRec", "isFinal", "true"), "{starts:?}");
    assert!(find("interfaceRec", "name", "Widgetable"), "{starts:?}");
    assert!(find("method", "param_names", "n;rest;more"), "{starts:?}");
    assert!(
        find("method", "param_types", "int;String;restParam"),
        "{starts:?}"
    );
    assert!(find("method", "result_type", "int"), "{starts:?}");
    assert!(find("field", "defaultValue", "1"), "{starts:?}");
    assert!(
        cdata_texts.iter().any(|t| t == "A widget thing."),
        "{cdata_texts:?}"
    );
    assert!(
        cdata_texts.iter().any(|t| t == "n the count"),
        "{cdata_texts:?}"
    );
}

#[test]
fn json_model_carries_full_shape_deterministically() {
    let doc = widget_document();
    let first = emit_json(&doc);
    let second = emit_json(&doc);
    assert_eq!(first, second);
    assert!(first.contains("\"name\": \"com.example\""));
    assert!(first.contains("\"fullname\": \"com.example:Widget\""));
    assert!(first.contains("\"kind\": \"getter\""));
    assert!(first.contains("\"kind\": \"constructor\""));
    assert!(first.contains("\"rest\": true"));
    assert!(first.contains("\"description\": \"A widget thing.\""));
    assert!(first.contains("\"name\": \"since\""));
    assert!(first.contains("\"value\": \"1.0\""));
}

#[test]
fn mxml_extraction_and_xml() {
    let doc = mxml_document();
    let xml = emit_toplevel_xml(&doc);
    assert!(xml.contains("<classRec name='Comp' fullname='Comp'"));
    assert!(xml.contains("namespace='' access='public'"));
    assert!(xml.contains("baseclass='spark.components:Group'"));
    assert!(xml.contains("<method name='handle' fullname='Comp/handle'"));
    assert!(xml.contains("<description><![CDATA[Handler doc.]]></description>"));
    assert!(xml.contains("<field name='val' fullname='Comp/val' type='int'"));
    assert!(xml.contains("<field name='btn' fullname='Comp/btn' type='spark.components:Button'"));
}

#[test]
fn html_pages_public_only_and_no_private_leak() {
    let mut doc = widget_document();
    doc.absorb(mxml_document());
    let out = crate::scratch("html");
    emit_html(&doc, &out, &HtmlOptions::default()).unwrap();

    let widget_html = std::fs::read_to_string(out.join("com/example/Widget.html")).unwrap();
    assert!(widget_html.contains("A widget thing."));
    assert!(widget_html.contains("Public Properties"));
    assert!(widget_html.contains("title"));
    assert!(widget_html.contains("label"));
    assert!(widget_html.contains("Public Constants"));
    assert!(widget_html.contains("Protected Methods"));
    // @private and internal/private members stay out of the HTML.
    assert!(!widget_html.contains("sneaky"));
    assert!(!widget_html.contains("Hidden state"));
    assert!(!widget_html.contains("No access modifier"));

    let index = std::fs::read_to_string(out.join("index.html")).unwrap();
    assert!(index.contains("com.example.Widget"));
    assert!(index.contains("Comp"));

    let summary = std::fs::read_to_string(out.join("class-summary.html")).unwrap();
    assert!(summary.contains("Widgetable"));

    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn html_omits_internal_type_page() {
    let src = "package p { /** Hidden. */ class Hidden {} /** Shown. */ public class Shown {} }";
    let program = asc_frontend::parser::parse(src).unwrap();
    let doc = extract_source(src, "inline.as", &program);
    let out = crate::scratch("html-internal");
    emit_html(&doc, &out, &HtmlOptions::default()).unwrap();
    assert!(out.join("p/Shown.html").exists());
    assert!(!out.join("p/Hidden.html").exists());
    let _ = std::fs::remove_dir_all(&out);
}
