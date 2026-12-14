//! Unit tests for parser rejection messages (public API only).
//!
//! Reference pins (`InterfaceCompiler.parse2` + Xerces):
//! `Parse error: '{child}' is not allowed to follow '{parent}'.`
//! (`mxml.InterfaceCompiler.InvalidToken`),
//! `The element type 'X' must be terminated by the matching end-tag
//! '</X>'.`, and
//! `The markup in the document following the root element must be
//! well-formed.`

use flex_mxml::{ParseError, parse, parse_all};

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

#[test]
fn stray_request_tag_is_generic_component() {
    // `MxmlScanner.findElementType` (`MxmlScanner.java:285-296`): in the
    // Flex2 lex state `<mx:request>` downgrades to START_ELEMENT, so the
    // parser accepts it as a generic component (the builder then reports
    // it cannot resolve `<mx:request>`, downstream of the parser).
    let doc = parse(&format!(
        "<s:Application {SPARK} {MX}><s:Button><mx:request/></s:Button></s:Application>"
    ))
    .expect("stray request tag parses as a generic component");
    assert!(doc.dump().contains("mx:request"), "{}", doc.dump());
}

#[test]
fn mismatched_end_tag_matches_xerces() {
    // quick-xml surfaces real mismatches as `Xml` errors first, so the
    // defensive `MismatchedEnd` arm is asserted through its rendering.
    let err = ParseError::MismatchedEnd {
        expected: "s:Button".to_string(),
        found: "s:Label".to_string(),
        line: 4,
        col: 3,
    };
    assert_eq!(
        err.to_string(),
        "The element type 's:Button' must be terminated by the matching end-tag '</s:Button>'."
    );
}

#[test]
fn trailing_content_matches_reference() {
    let err = parse(&format!("<s:A {SPARK}/><s:B {SPARK}/>")).unwrap_err();
    assert!(matches!(err, ParseError::TrailingContent { .. }), "{err:?}");
    assert_eq!(
        err.to_string(),
        "The markup in the document following the root element must be well-formed."
    );
}

#[test]
fn binding_in_declarations_rejected() {
    // The grammar admits `parseBinding` under `Declarations`
    // (`Grammar.jj:311-332`, `399`); `DocumentBuilder.java:767` rejects
    // it there with `LanguageNodeInDeclarationError`.
    let err = parse(&format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Binding source=\"a\" destination=\"b\"/></fx:Declarations></s:Application>"
    ))
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "'<fx:Binding>' must be a child of the root tag."
    );
}

#[test]
fn service_elements_parse() {
    // `v11-rpc` / `v29-rpc-args` shapes: `RemoteObject` and `WebService`
    // with operations, methods, arguments and requests all parse.
    let doc = parse(&format!(
        "<s:Application {SPARK} {FX} {MX}><fx:Declarations>\
         <mx:RemoteObject id=\"ro\" destination=\"d\">\
         <mx:method name=\"m\"><mx:arguments><a>1</a></mx:arguments></mx:method>\
         </mx:RemoteObject>\
         <mx:WebService id=\"ws\" wsdl=\"u\">\
         <mx:operation name=\"op\"><mx:request><a>1</a></mx:request></mx:operation>\
         </mx:WebService></fx:Declarations></s:Application>"
    ))
    .expect("service elements must parse");
    let dump = doc.dump();
    assert!(dump.contains("RemoteObject"), "{dump}");
    assert!(dump.contains("WebService"), "{dump}");
    assert!(dump.contains("Method"), "{dump}");
    assert!(dump.contains("Arguments"), "{dump}");
    assert!(dump.contains("Operation"), "{dump}");
    assert!(dump.contains("Request"), "{dump}");
}

#[test]
fn data_elements_parse() {
    // `v06` / `v08` / `v10` shapes: `Model`, `XML`, `XMLList` and
    // `Vector` with mixed content all parse.
    let doc = parse(&format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Model id=\"m\"><data><name>bob</name></data></fx:Model>\
         <fx:XML id=\"x\"><root><a>1</a></root></fx:XML>\
         <fx:XMLList id=\"l\"><i>one</i><i>two</i></fx:XMLList>\
         <fx:Vector type=\"String\" id=\"v\"><fx:String>a</fx:String></fx:Vector>\
         </fx:Declarations></s:Application>"
    ))
    .expect("data elements must parse");
    let dump = doc.dump();
    for want in ["Model", "Xml", "XmlList", "Vector"] {
        assert!(dump.contains(want), "{dump}");
    }
}

#[test]
fn structural_elements_parse() {
    // `v12` / `v14` / `v19` shapes: `Library`/`Definition`, `Private`,
    // `DesignLayer`, `Reparent` and inline `Component` all parse.
    let doc = parse(&format!(
        "<s:Application {SPARK} {FX}><fx:Library><fx:Definition name=\"d\">\
         <s:Button label=\"x\"/></fx:Definition></fx:Library>\
         <fx:Private><s:Button label=\"y\"/></fx:Private>\
         <fx:DesignLayer id=\"layer\"><s:Button label=\"z\"/></fx:DesignLayer>\
         <fx:Reparent target=\"b1\" includeIn=\"s1\"/>\
         <fx:Declarations><fx:Component className=\"R\">\
         <s:Button label=\"w\"/></fx:Component></fx:Declarations></s:Application>"
    ))
    .expect("structural elements must parse");
    let dump = doc.dump();
    for want in [
        "Library",
        "Definition",
        "Private",
        "DesignLayer",
        "Reparent",
        "InlineComponent",
    ] {
        assert!(dump.contains(want), "{dump}");
    }
}

#[test]
fn vector_without_type_rejected() {
    // `e15-vector-no-type` shape: the reference requires `type`
    // (`mxml.InterfaceCompiler.VectorTypeRequired`).
    let err = parse(&format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Vector id=\"v\"><fx:String>a</fx:String></fx:Vector>\
         </fx:Declarations></s:Application>"
    ))
    .unwrap_err();
    assert_eq!(err, ParseError::VectorTypeRequired { line: 1 });
    assert_eq!(
        err.to_string(),
        "'type' is a required attribute for the Vector tag."
    );
}

#[test]
fn state_without_name_rejected() {
    // `e18-state-no-name` shape: the reference requires `name`
    // (`mxml.InterfaceCompiler.StateNameRequired`).
    let err = parse(&format!(
        "<s:Application {SPARK} {FX} {MX}>\
         <s:states><s:State/></s:states></s:Application>"
    ))
    .unwrap_err();
    assert_eq!(err, ParseError::StateNameRequired { line: 1 });
    assert_eq!(
        err.to_string(),
        "'name' is a required attribute for the State tag."
    );
}

#[test]
fn xml_roots_parse_freely() {
    // Root counts are a builder rule (`XMLBuilder.OnlyOneRootTag`,
    // enforced in `flex-compiler-core`): the parser keeps every child.
    for inner in ["<a/><b/>", "", "<a/>"] {
        let doc = parse(&format!(
            "<s:Application {SPARK} {FX}><fx:Declarations>\
             <fx:XML id=\"x\">{inner}</fx:XML>\
             </fx:Declarations></s:Application>"
        ))
        .expect("inline XML roots parse");
        assert!(doc.dump().contains("Xml"));
    }
}

#[test]
fn unclosed_tag_matches_xerces() {
    // Fabricated `e01-unclosed-tag` shape: quick-xml reports
    // `expected `</s:Button>`, but `</s:Application>` was found`; the
    // scanner normalizes it to `MismatchedEnd` with the Xerces wording
    // the reference reports.
    let err = parse(&format!(
        "<s:Application {SPARK}>\
         <s:Button id=\"b1\" label=\"x\">\
         </s:Application>"
    ))
    .unwrap_err();
    assert_eq!(
        err,
        ParseError::MismatchedEnd {
            expected: "s:Button".to_string(),
            found: "s:Application".to_string(),
            line: 1,
            col: 90,
        }
    );
    assert_eq!(
        err.to_string(),
        "The element type 's:Button' must be terminated by the matching end-tag '</s:Button>'."
    );
}

#[test]
fn parse_all_clean_document_matches_parse() {
    // No diagnostics: `parse_all` accepts exactly what `parse` accepts.
    let text = format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Vector type=\"String\" id=\"v\"><fx:String>a</fx:String></fx:Vector>\
         </fx:Declarations><s:Button id=\"b1\" label=\"x\"/></s:Application>"
    );
    let from_parse = parse(&text).expect("valid document parses");
    let from_all = parse_all(&text).expect("valid document has no diagnostics");
    assert_eq!(from_parse.dump(), from_all.dump());
}

#[test]
fn parse_all_single_error_matches_parse() {
    // One broken element: the single collected diagnostic is the same
    // error `parse` reports (byte-for-byte rendering preserved).
    let text = format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Vector id=\"v\"><fx:String>a</fx:String></fx:Vector>\
         </fx:Declarations></s:Application>"
    );
    let single = parse(&text).unwrap_err();
    let all = parse_all(&text).unwrap_err();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0], single);
    assert_eq!(all[0], ParseError::VectorTypeRequired { line: 1 });
}

#[test]
fn parse_all_collects_sibling_errors_in_order() {
    // Two broken siblings: both diagnostics are reported in document
    // order instead of bailing on the first (element-level recovery).
    let text = format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Vector id=\"a\"><fx:String>x</fx:String></fx:Vector>\
         <fx:Vector id=\"b\"><fx:String>y</fx:String></fx:Vector>\
         <s:Button id=\"ok\" label=\"fine\"/>\
         </fx:Declarations></s:Application>"
    );
    // Single-error `parse` still bails on the first sibling.
    assert_eq!(
        parse(&text).unwrap_err(),
        ParseError::VectorTypeRequired { line: 1 }
    );
    let all = parse_all(&text).unwrap_err();
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(
        all.iter()
            .all(|e| matches!(e, ParseError::VectorTypeRequired { .. }))
    );
}

#[test]
fn parse_all_skips_only_the_broken_subtree() {
    // Recovery continues after the broken element: a later valid sibling
    // still parses, and a trailing structural failure joins the errors.
    let text = format!(
        "<s:Application {SPARK} {FX}>\
         <s:states><s:State/></s:states>\
         <s:Button id=\"ok\" label=\"fine\"/>\
         </s:Application>"
    );
    let all = parse_all(&text).unwrap_err();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0], ParseError::StateNameRequired { line: 1 });
}

#[test]
fn processing_instructions_are_collected_as_warnings() {
    // `mu-mxml-pi` shape: a non-`xml` PI is collected on the document
    // (`MxmlScanner.processingInstruction` warns + ignores it); the
    // `<?xml …?>` declaration is not a PI warning.
    let doc = parse(&format!(
        "<?xml version=\"1.0\"?><s:Application {SPARK} {FX}>\
         <?bogus hello?><s:Button id=\"b\" label=\"x\"/></s:Application>"
    ))
    .expect("document with a bogus PI must parse");
    assert_eq!(doc.pi_warnings.len(), 1, "{:?}", doc.pi_warnings);
    // quick-xml's PI content excludes the target: `hello` is the payload.
    assert_eq!(doc.pi_warnings[0].trim(), "hello");
}

#[test]
fn unclosed_style_reports_child_after_text() {
    // `mu-mxml-style-open` shape: an element inside `<fx:Style>` (text-
    // only leaf) is rejected naming the preceding character data, at
    // the child element's position.
    let err = parse(&format!(
        "<s:Application {SPARK} {FX}><fx:Style>.a {{ color: red;\n<s:VGroup/></fx:Style></s:Application>"
    ))
    .unwrap_err();
    assert_eq!(
        err,
        ParseError::UnexpectedElementAt {
            qualified: "s:VGroup".to_string(),
            parent: ".a { color: red;\n".to_string(),
            line: 2,
            col: 1,
        }
    );
}

#[test]
fn prolog_only_document_reports_empty_token_at_eof() {
    // `mu-mxml-prolog-only` shape: a lone XML declaration leaves the
    // grammar at EOF — `Parse error: '' is not allowed to follow ''`
    // positioned at the EOF (line 2, col 1 after the trailing newline).
    let err = parse("<?xml version=\"1.0\"?>\n").unwrap_err();
    assert_eq!(err, ParseError::EmptyDocument { line: 2, col: 1 });
    assert_eq!(
        err.to_string(),
        "Parse error: '' is not allowed to follow ''."
    );
}

#[test]
fn tiny_inputs_report_premature_end_of_file() {
    // Reference-probed boundary: inputs up to three bytes with no root
    // element report premature EOF instead of the empty-token error.
    for src in ["", " ", "\n\n", "   "] {
        assert_eq!(
            parse(src).unwrap_err(),
            ParseError::PrematureEndOfFile,
            "{src:?}"
        );
    }
    let err = parse("    ").unwrap_err();
    assert_eq!(err, ParseError::EmptyDocument { line: 1, col: 5 });
}

#[test]
fn documents_without_processing_instructions_have_no_pi_warnings() {
    let doc = parse(&format!(
        "<s:Application {SPARK} {FX}><s:Button id=\"b\" label=\"x\"/></s:Application>"
    ))
    .expect("plain document parses");
    assert!(doc.pi_warnings.is_empty(), "{:?}", doc.pi_warnings);
}
