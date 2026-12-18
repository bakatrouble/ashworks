//! `format_mxml` pins (FLEX-74 follow-up 13): element layout,
//! verbatim fragments (comments/CDATA/PIs/prolog/Script), and
//! adopted-style normalizations (attr quotes, entity spelling).

use flex_sdk_cli::asformat::{FormatOptions, format_mxml};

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
fn script_cdata_content_is_formatted() {
    // FU17: gated CDATA Script content formats as AS
    // (member-shaped, via the class wrap); wrapper bytes
    // outside the content region are preserved and the
    // result is idempotent.
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Script><![CDATA[\nprivate function  go( ):void{\n\tx=1;\n}\n]]></fx:Script></fx:Application>\n";
    assert_eq!(
        assert_stable(src),
        "<fx:Application xmlns:fx=\"urn:fx\">\n\
         \t<fx:Script>\n\
         \t\t<![CDATA[\n\
         \t\t\tprivate function go(): void {\n\
         \t\t\t\tx = 1;\n\
         \t\t\t}\n\
         \t\t]]>\n\
         \t</fx:Script>\n\
         </fx:Application>\n"
    );
}

#[test]
fn script_plain_text_gains_cdata_like_royale() {
    // Royale always CDATA-wraps Script output; the port
    // mirrors the framing inside the formatted segment.
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Script>private function go():void{x=1;}</fx:Script></fx:Application>\n";
    assert_eq!(
        assert_stable(src),
        "<fx:Application xmlns:fx=\"urn:fx\">\n\
         \t<fx:Script>\n\
         \t\t<![CDATA[\n\
         \t\t\tprivate function go(): void { x = 1; }\n\
         \t\t]]>\n\
         \t</fx:Script>\n\
         </fx:Application>\n"
    );
}

#[test]
fn script_gated_out_classes_stay_verbatim() {
    // FU17 gates: entities, markup gaps, attributes,
    // malformed AS, non-mx/fx prefixes — element bytes are
    // preserved exactly while siblings still format.
    let cases = [
        "<fx:Script>if (a &lt; b) { go( ); }</fx:Script>",
        "<fx:Script>private function go():void{<!-- c -->go2( );}</fx:Script>",
        "<fx:Script foo=\"1\"><![CDATA[private function go():void{ x=1; }]]></fx:Script>",
        "<fx:Script><![CDATA[private function go(:void{ x=1; }]]></fx:Script>",
        "<Script><![CDATA[private function go():void{ x=1; }]]></Script>",
    ];
    for script in cases {
        let src =
            format!("<fx:Application xmlns:fx=\"urn:fx\">{script}<fx:Button/></fx:Application>\n");
        let out = assert_stable(&src);
        assert!(out.contains(script), "{script} not verbatim in:\n{out}");
        assert!(out.contains("<fx:Button/>"), "{out}");
    }
}

#[test]
fn metadata_cdata_formats_plain_stays_plain() {
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Metadata><![CDATA[[Bindable]\npublic var y:int;]]></fx:Metadata></fx:Application>\n";
    let out = assert_stable(src);
    assert!(
        out.contains("[Bindable]\n\t\t\tpublic var y: int;"),
        "{out}"
    );
    assert!(out.contains("<![CDATA["), "{out}");
    // Plain-text Metadata is emitted without added CDATA when
    // the formatted body is markup-safe.
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Metadata>[Bindable] public var y:int;</fx:Metadata></fx:Application>\n";
    let out = assert_stable(src);
    assert!(!out.contains("<![CDATA["), "{out}");
    assert!(out.contains("public var y: int;"), "{out}");
}

#[test]
fn script_formatting_honors_format_options() {
    // FU16 semicolons mode and indentation options apply
    // inside Scripts (IGNORE preserves missing semis).
    let src = "<fx:Application xmlns:fx=\"urn:fx\"><fx:Script><![CDATA[private function go():void{\nx=1\n}]]></fx:Script></fx:Application>\n";
    let ignore = FormatOptions {
        semicolons: flex_sdk_cli::asformat::Semicolons::Ignore,
        ..FormatOptions::default()
    };
    let out = format_mxml(src, &ignore).unwrap();
    assert!(out.contains("x = 1\n"), "{out:?}");
    assert!(!out.contains("x = 1;"), "{out:?}");
    let spaces = FormatOptions {
        use_spaces: true,
        tab_size: 2,
        ..FormatOptions::default()
    };
    let out = format_mxml(src, &spaces).unwrap();
    assert!(
        out.contains("\n      private function go(): void {"),
        "{out:?}"
    );
    assert_eq!(format_mxml(&out, &spaces).unwrap(), out);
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
