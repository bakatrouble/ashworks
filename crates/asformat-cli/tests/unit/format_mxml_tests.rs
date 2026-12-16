//! `format_mxml` pins (FLEX-74 follow-up 13): element layout,
//! verbatim fragments (comments/CDATA/PIs/prolog/Script), and
//! adopted-style normalizations (attr quotes, entity spelling).

use asformat_cli::{FormatOptions, format_mxml};

fn fmt(src: &str) -> String {
    format_mxml(src, &FormatOptions::default()).unwrap()
}

fn assert_stable(src: &str) -> String {
    let once = fmt(src);
    assert_eq!(fmt(&once), once, "not idempotent for {src:?}");
    once
}

#[test]
fn elements_indent_by_depth() {
    let src = "<fx:Application xmlns:fx='http://ns.adobe.com/mxml/2009'><fx:Button label='go'/><fx:Label text='hi'/></fx:Application>\n";
    assert_eq!(
        assert_stable(src),
        "<fx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\">\n\
         \t<fx:Button label=\"go\"/>\n\
         \t<fx:Label text=\"hi\"/>\n\
         </fx:Application>\n"
    );
}

#[test]
fn namespaces_precede_attributes_and_names_keep_prefixes() {
    let src = "<s:Group xmlns:s=\"urn:s\" xmlns=\"urn:default\" s:id='g' plain=\"1\"><s:Item/></s:Group>\n";
    let out = assert_stable(src);
    assert!(
        out.starts_with("<s:Group xmlns:s=\"urn:s\" xmlns=\"urn:default\" s:id=\"g\" plain=\"1\">"),
        "{out}"
    );
}

#[test]
fn text_only_and_mixed_bodies_stay_inline() {
    let text_only = "<fx:String xmlns:fx=\"urn:fx\">hello &amp; bye</fx:String>";
    assert_eq!(
        assert_stable(text_only),
        "<fx:String xmlns:fx=\"urn:fx\">hello &amp; bye</fx:String>\n"
    );
    let mixed = "<fx:HGroup xmlns:fx=\"urn:fx\">pre <fx:Spacer width=\"4\"/> post</fx:HGroup>";
    assert_eq!(
        assert_stable(mixed),
        "<fx:HGroup xmlns:fx=\"urn:fx\">pre <fx:Spacer width=\"4\"/> post</fx:HGroup>\n"
    );
}

#[test]
fn paired_empty_and_self_closing_forms_preserved() {
    assert_eq!(
        assert_stable("<fx:Spacer xmlns:fx=\"urn:fx\"></fx:Spacer>"),
        "<fx:Spacer xmlns:fx=\"urn:fx\"></fx:Spacer>\n"
    );
    assert_eq!(
        assert_stable("<fx:Spacer xmlns:fx=\"urn:fx\"/>"),
        "<fx:Spacer xmlns:fx=\"urn:fx\"/>\n"
    );
}

#[test]
fn comments_pis_cdata_and_prolog_are_verbatim() {
    let src = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- head -->\n<fx:Application xmlns:fx=\"urn:fx\">\n<?pi data?>\n<fx:String><![CDATA[a <b> & c]]></fx:String>\n</fx:Application>\n";
    let out = assert_stable(src);
    assert!(
        out.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n"),
        "{out}"
    );
    assert!(out.contains("<!-- head -->"), "{out}");
    assert!(out.contains("<?pi data?>"), "{out}");
    assert!(out.contains("<![CDATA[a <b> & c]]>"), "{out}");
}

#[test]
fn script_blocks_are_byte_identical() {
    let script = "<fx:Script><![CDATA[\nprivate function  go( ):void{\n\tx=1;\n}\n]]></fx:Script>";
    let src = format!("<fx:Application xmlns:fx=\"urn:fx\">{script}</fx:Application>\n");
    let out = assert_stable(&src);
    assert!(out.contains(script), "{out}");
}

#[test]
fn spaces_option_reindents() {
    let opts = FormatOptions {
        use_spaces: true,
        tab_size: 2,
        ..FormatOptions::default()
    };
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Button/></fx:Application>";
    assert_eq!(
        format_mxml(src, &opts).unwrap(),
        "<fx:Application xmlns:fx=\"urn:fx\">\n  <fx:Button/>\n</fx:Application>\n"
    );
}

#[test]
fn malformed_and_empty_inputs_are_refused() {
    for src in ["", "not xml at all", "<fx:Application>", "<a/><b/>"] {
        let err = format_mxml(src, &FormatOptions::default()).unwrap_err();
        assert!(
            err.to_string().contains("XML parse refused"),
            "{src:?}: {err}"
        );
    }
}

#[test]
fn attr_entities_normalize_to_escaped_form() {
    // Adopted style: decoded value re-escaped by genco-xml.
    let src = "<fx:Label xmlns:fx=\"urn:fx\" text=\"a &amp; &quot;b&quot;\"/>";
    let out = assert_stable(src);
    assert!(out.contains("text=\"a &amp; &quot;b&quot;\""), "{out}");
}
