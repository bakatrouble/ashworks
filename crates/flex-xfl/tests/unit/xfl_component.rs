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
