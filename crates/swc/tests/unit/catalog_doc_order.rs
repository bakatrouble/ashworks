//! Slice 29: `SwcCatalog.libraries` preserves catalog.xml
//! document order (IndexMap insertion order), so `values()`
//! consumers never see process-random HashMap order. The
//! synthetic document lists `b-second.swf` before
//! `a-first.swf` (neither sorted nor reverse-sorted across
//! the two slots a repeated element would keep), with a
//! cross-library duplicate def carrying different
//! checksums — the exact shape that used to flip
//! first-insert-wins resolution between processes.

use flex_swc::parse_catalog_xml;

const MULTI_LIBRARY_CATALOG: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions><swc version="1.2"/><flex version="4.16.1"/></versions>
  <libraries>
    <library path="b-second.swf">
      <script name="BScript" mod="100" signatureChecksum="111">
        <def id="dup:Same"/><def id="b:Only"/>
        <dep id="x:DepB" type="i"/>
      </script>
      <script name="BExtra" mod="101">
        <def id="b:Extra"/>
      </script>
    </library>
    <library path="a-first.swf">
      <script name="AScript" mod="200" signatureChecksum="222">
        <def id="dup:Same"/><def id="a:Only"/>
        <dep id="x:DepA" type="s"/>
      </script>
      <script name="AExtra" mod="201">
        <def id="a:Extra"/>
      </script>
    </library>
    <library path="b-second.swf">
      <script name="BLater" mod="300" signatureChecksum="333">
        <def id="b:Later"/>
      </script>
    </library>
  </libraries>
</swc>
"#;

#[test]
fn multi_library_catalog_preserves_document_order() {
    let catalog = parse_catalog_xml(MULTI_LIBRARY_CATALOG).expect("parse multi-library catalog");
    let keys: Vec<&str> = catalog.libraries.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["b-second.swf", "a-first.swf"],
        "first-appearance document order (repeat merges into first slot)"
    );
    let scripts: Vec<&str> = catalog
        .libraries
        .values()
        .flat_map(|lib| lib.scripts.iter().map(|s| s.name.as_str()))
        .collect();
    assert_eq!(
        scripts,
        ["BScript", "BExtra", "BLater", "AScript", "AExtra"],
        "values() script sequence is document order, repeat appended in place"
    );
    // First-insert-wins over the document-ordered sequence
    // resolves the cross-library duplicate to BScript (111).
    let first = catalog
        .libraries
        .values()
        .flat_map(|lib| lib.scripts.iter())
        .find(|s| s.defs.iter().any(|d| d == "dup:Same"))
        .expect("duplicate def script");
    assert_eq!(first.name, "BScript");
    assert_eq!(first.signature_checksum, Some(111));
}

#[test]
fn single_library_catalog_order_unchanged() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<swc>
  <versions><swc version="1.2"/></versions>
  <libraries>
    <library path="library.swf">
      <script name="Main" mod="1" signatureChecksum="7">
        <def id="Main"/>
      </script>
    </library>
  </libraries>
</swc>
"#;
    let catalog = parse_catalog_xml(xml).expect("parse single-library catalog");
    let keys: Vec<&str> = catalog.libraries.keys().map(String::as_str).collect();
    assert_eq!(keys, ["library.swf"]);
    let scripts: Vec<&str> = catalog
        .libraries
        .values()
        .flat_map(|lib| lib.scripts.iter().map(|s| s.name.as_str()))
        .collect();
    assert_eq!(scripts, ["Main"]);
}
