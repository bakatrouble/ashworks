//! `DOMComponentItem` parse pins: component definitions
//! parse as `SymbolType::Component` with timeline and
//! linkage attrs preserved (lowering gates them — see
//! flex-media `xfl_component`).

use super::xfl::{SYMBOL_DOC, scratch, write_zip};
use flex_xfl::{SymbolType, XflPackage};

const COMPONENT_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMComponentItem xmlns="http://ns.adobe.com/xfl/2008/2008" name="Comp" linkageClassName="fl.controls.Button" linkageExportForAS="true" actionscriptClass="fl.controls.Button" tooltip="Button">
 <timeline><DOMTimeline name="Comp"><layers><DOMLayer name="s"><frames><DOMFrame index="0"><elements><DOMShape/></elements></DOMFrame></frames></DOMLayer></layers></DOMTimeline></timeline>
 <parametersAsXML><![CDATA[<property id="label"><Inspectable defaultValue="OK"/></property>]]></parametersAsXML>
</DOMComponentItem>"#;

#[test]
fn component_item_parses_as_component_with_timeline() {
    let dir = scratch("component-item");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Comp.xml", COMPONENT_XML.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let symbol = pkg.parse_symbol("LIBRARY/Comp.xml").unwrap();
    assert_eq!(symbol.name.as_deref(), Some("Comp"));
    assert_eq!(symbol.symbol_type, SymbolType::Component);
    assert_eq!(
        symbol
            .linkage_attrs
            .get("linkageClassName")
            .map(String::as_str),
        Some("fl.controls.Button")
    );
    assert_eq!(
        symbol
            .raw_attrs
            .get("actionscriptClass")
            .map(String::as_str),
        Some("fl.controls.Button")
    );
    let timeline = symbol.timeline.expect("timeline preserved");
    assert_eq!(timeline.layers.len(), 1);
    assert_eq!(timeline.layers[0].frames.len(), 1);
}

/// Rule: component payload parses typed (follow-up
/// 78): definition `parametersAsXML` CDATA entries
/// (`<property id><Inspectable …/>`, FFDec
/// ComponentConverter parameterXml) land as typed
/// `ComponentParam`s; malformed CDATA or unknown
/// attributes gate at parse. Instance
/// `parametersAsXML` carries as raw payload text on
/// the element (direct text by element name, typed
/// at lowering when that lands).
#[test]
fn component_parameters_parse_typed() {
    let dir = scratch("component-params");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Comp.xml", COMPONENT_XML.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let symbol = pkg.parse_symbol("LIBRARY/Comp.xml").unwrap();
    assert_eq!(symbol.component_params.len(), 1);
    let param = &symbol.component_params[0];
    assert_eq!(param.id, "label");
    assert_eq!(
        param.inspectable.get("defaultValue").map(String::as_str),
        Some("OK")
    );
    assert_eq!(
        symbol.parameters_xml.as_deref(),
        Some("<property id=\"label\"><Inspectable defaultValue=\"OK\"/></property>")
    );
}

/// Rule: malformed component payload gates loudly at
/// parse (no payload, no fallback).
#[test]
fn component_parameters_malformed_gate() {
    let bad = COMPONENT_XML.replace(
        "<property id=\"label\"><Inspectable defaultValue=\"OK\"/></property>",
        "<property><Inspectable/></property>",
    );
    let dir = scratch("component-params-bad");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Comp.xml", bad.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    assert!(
        pkg.parse_symbol("LIBRARY/Comp.xml").is_err(),
        "missing id gates"
    );
}

/// Rule: definition payload children beyond
/// `parametersAsXML` parse-and-preserve (follow-up
/// 88): `classProperties` CDATA text (FFDec
/// `As2ComponentConverter.java:718-719` write form,
/// `<classDefs><classDef id=…/>` vocabulary) rides
/// raw; `customIcon/CustomIcon` attrs incl. `href`
/// (FFDec `ComponentConverter.java:254-261`) land
/// verbatim. Lowering still gates whole-symbol.
#[test]
fn component_payload_children_preserve() {
    let xml = COMPONENT_XML.replace(
        "</DOMComponentItem>",
        "  <classProperties><![CDATA[<classDefs><classDef id=\"Boolean\"/><classDef id=\"String\"/></classDefs>]]></classProperties>\n  <customIcon><CustomIcon href=\"comp_icon.dat\" width=\"18\" height=\"18\"/></customIcon>\n </DOMComponentItem>",
    );
    let dir = scratch("component-payload-children");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Comp.xml", xml.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let symbol = pkg.parse_symbol("LIBRARY/Comp.xml").unwrap();
    let class_props = symbol
        .class_properties_xml
        .as_deref()
        .expect("classProperties preserved");
    assert!(
        class_props.contains("<classDef id=\"Boolean\"/>"),
        "{class_props}"
    );
    let icon = symbol.custom_icon.expect("customIcon preserved");
    assert_eq!(icon.get("href").map(String::as_str), Some("comp_icon.dat"));
    assert_eq!(icon.get("width").map(String::as_str), Some("18"));
}

/// Rule: malformed payload children gate at parse
/// (follow-up 88): unparseable `classProperties`
/// CDATA or a `customIcon` wrapper without its
/// `CustomIcon` child are loud parse errors.
#[test]
fn component_payload_children_malformed_gate() {
    let bad_class = COMPONENT_XML.replace(
        "</DOMComponentItem>",
        "  <classProperties><![CDATA[<classDefs><classDef></classDefs>]]></classProperties>\n </DOMComponentItem>",
    );
    let dir = scratch("component-payload-bad-class");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Comp.xml", bad_class.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    assert!(
        pkg.parse_symbol("LIBRARY/Comp.xml").is_err(),
        "malformed classProperties gates"
    );

    let bad_icon = COMPONENT_XML.replace(
        "</DOMComponentItem>",
        "  <customIcon></customIcon>\n </DOMComponentItem>",
    );
    let dir = scratch("component-payload-bad-icon");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Comp.xml", bad_icon.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    assert!(
        pkg.parse_symbol("LIBRARY/Comp.xml").is_err(),
        "customIcon without CustomIcon gates"
    );
}

/// Rule: `DOMComponentInstance` parses as a symbol
/// instance (follow-up 79): library ref + name +
/// instance parametersAsXML payload carried raw;
/// lowering still gates via the component symbol.
#[test]
fn component_instance_parses_with_payload() {
    let doc = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/">
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="Art"><frames>
   <DOMFrame index="0"><elements>
    <DOMComponentInstance libraryItemName="Comp" name="btn1" uniqueID="1">
     <parametersAsXML><![CDATA[<property id="label"><Inspectable defaultValue="Go"/></property>]]></parametersAsXML>
    </DOMComponentInstance>
   </elements></DOMFrame></frames></DOMLayer>
  </layers></DOMTimeline></timelines>
 </DOMDocument>"#;
    let dir = scratch("component-instance");
    let path = write_zip(&dir, &[("DOMDocument.xml", doc.as_bytes())]);
    let pkg = XflPackage::open(&path).unwrap();
    let parsed = pkg.parse_document().unwrap();
    let element = &parsed.timelines[0].layers[0].frames[0].elements[0];
    assert_eq!(element.kind, flex_xfl::ElementKind::SymbolInstance);
    assert_eq!(element.library_item_ref.as_deref(), Some("Comp"));
    assert_eq!(element.name.as_deref(), Some("btn1"));
    let payload = element
        .text_content
        .as_deref()
        .expect("instance payload text");
    assert!(payload.contains("<property id=\"label\">"), "{payload}");
}
