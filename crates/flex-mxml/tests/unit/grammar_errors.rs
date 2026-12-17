//! Grammar.jj / scanner error-message parity (public API only).
//!
//! Reference pins: `InterfaceCompiler.parseMXML` remaps the JavaCC
//! `ParseException` to `InvalidToken`
//! (`Parse error: '{child}' is not allowed to follow '{parent}'.`,
//! `compiler_en.properties:449`, token images are `<Tag>` for elements,
//! `</Tag>` for end tags, character data for CDATA, `''` at EOF) and the
//! Xerces scanner messages in `XMLMessages.properties`
//! (`EntityNotDeclared`, `OpenQuoteExpected`, `ETagUnterminated`,
//! `PrematureEOF`'s sibling `XML document structures must start and end
//! within the same entity.`, ...), surfaced through
//! `MxmlScanner`/`InterfaceCompiler.java:598-644`.

use flex_mxml::parse;

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

fn app(inner: &str) -> String {
    format!("<s:Application {SPARK} {FX} {MX}>{inner}</s:Application>")
}

#[allow(clippy::expect_used, reason = "test helper: parser must reject")]
fn err_text(source: &str) -> String {
    parse(source)
        .expect_err("document must be rejected")
        .to_string()
}

#[test]
fn leaf_child_without_text_follows_start_tag() {
    // JavaCC previous token for `<fx:Script><s:Button/>` is the
    // START_SCRIPT token (`Grammar.jj:361-373`), image `<fx:Script>`.
    assert_eq!(
        err_text(&app("<fx:Script><s:Button/></fx:Script>")),
        "Parse error: '<s:Button>' is not allowed to follow '<fx:Script>'."
    );
}

#[test]
fn declarations_text_is_invalid_token() {
    // `parseDeclarations` (`Grammar.jj:311-332`) admits no CDATA.
    assert_eq!(
        err_text(&app("<fx:Declarations>hello</fx:Declarations>")),
        "Parse error: 'hello' is not allowed to follow '<fx:Declarations>'."
    );
}

#[test]
fn declarations_script_is_invalid_token() {
    // `parseDeclarations` admits service/faceless/UI/design-layer only.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Script>var x;</fx:Script></fx:Declarations>"
        )),
        "Parse error: '<fx:Script>' is not allowed to follow '<fx:Declarations>'."
    );
}

#[test]
fn library_non_definition_child_is_invalid_token() {
    // `parseLibrary` (`Grammar.jj:950-966`): Definition children only.
    assert_eq!(
        err_text(&app("<fx:Library><s:Button/></fx:Library>")),
        "Parse error: '<s:Button>' is not allowed to follow '<fx:Library>'."
    );
}

#[test]
fn definition_second_child_follows_first_end_tag() {
    // `parseDefinition` (`Grammar.jj:974-987`): at most one child; the
    // JavaCC previous token is the first child's END_ELEMENT.
    assert_eq!(
        err_text(&app(
            "<fx:Library><fx:Definition name=\"d\"><s:Button/><s:Label/></fx:Definition></fx:Library>"
        )),
        "Parse error: '<s:Label>' is not allowed to follow '</s:Button>'."
    );
}

#[test]
fn definition_text_is_invalid_token() {
    assert_eq!(
        err_text(&app(
            "<fx:Library><fx:Definition name=\"d\">hi<s:Button/></fx:Definition></fx:Library>"
        )),
        "Parse error: 'hi' is not allowed to follow '<fx:Definition>'."
    );
}

#[test]
fn inline_component_text_is_invalid_token() {
    // `parseInlineComponent` (`Grammar.jj:896-909`): no CDATA alternative.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Component>hello<s:Button/></fx:Component></fx:Declarations>"
        )),
        "Parse error: 'hello' is not allowed to follow '<fx:Component>'."
    );
}

#[test]
fn state_script_child_is_invalid_token() {
    // `parseState` (`Grammar.jj:409-429`): no language components.
    assert_eq!(
        err_text(&app(
            "<s:states><s:State name=\"x\"><fx:Script>var x;</fx:Script></s:State></s:states>"
        )),
        "Parse error: '<fx:Script>' is not allowed to follow '<s:State>'."
    );
}

#[test]
fn binding_text_is_invalid_token() {
    // `parseBinding` (`Grammar.jj:551-562`): empty production.
    assert_eq!(
        err_text(&app(
            "<fx:Binding source=\"a\" destination=\"b\">hello</fx:Binding>"
        )),
        "Parse error: 'hello' is not allowed to follow '<fx:Binding>'."
    );
}

#[test]
fn reparent_child_is_invalid_token() {
    // `parseReparent` (`Grammar.jj:914-925`): empty production.
    assert_eq!(
        err_text(&app("<fx:Reparent target=\"b\"><s:Button/></fx:Reparent>")),
        "Parse error: '<s:Button>' is not allowed to follow '<fx:Reparent>'."
    );
}

#[test]
fn http_service_text_is_invalid_token() {
    // `parseHTTPService` (`Grammar.jj:868-885`): request/UI children only.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><mx:HTTPService id=\"h\">hello</mx:HTTPService></fx:Declarations>"
        )),
        "Parse error: 'hello' is not allowed to follow '<mx:HTTPService>'."
    );
}

#[test]
fn remote_object_string_child_is_invalid_token() {
    // `parseRemoteObject` (`Grammar.jj:711-728`): method/UI children only.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><mx:RemoteObject id=\"r\"><fx:String>x</fx:String></mx:RemoteObject></fx:Declarations>"
        )),
        "Parse error: '<fx:String>' is not allowed to follow '<mx:RemoteObject>'."
    );
}

#[test]
fn array_script_child_is_invalid_token() {
    // `parseArray` (`Grammar.jj:497-522`) admits no Script/Binding/Model.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Array id=\"a\"><fx:Script>var x;</fx:Script></fx:Array></fx:Declarations>"
        )),
        "Parse error: '<fx:Script>' is not allowed to follow '<fx:Array>'."
    );
}

#[test]
fn model_script_child_is_invalid_token() {
    // `parseModel` (`Grammar.jj:431-453`): primitives/arrays/vectors/anon.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\"><fx:Script>var x;</fx:Script></fx:Model></fx:Declarations>"
        )),
        "Parse error: '<fx:Script>' is not allowed to follow '<fx:Model>'."
    );
}

#[test]
fn request_string_child_is_invalid_token() {
    // `parseRequest` (`Grammar.jj:838-861`): CDATA/anonymous only.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><mx:WebService id=\"w\"><mx:operation name=\"o\">\
             <mx:request><fx:String>x</fx:String></mx:request></mx:operation></mx:WebService></fx:Declarations>"
        )),
        "Parse error: '<fx:String>' is not allowed to follow '<mx:request>'."
    );
}

#[test]
fn language_root_follows_empty_token() {
    // `parseApplication` (`Grammar.jj:213-223`) expects START_ELEMENT;
    // the previous token image at document start is `''`.
    assert_eq!(
        err_text(&format!("<fx:Script {SPARK} {FX}>var x;</fx:Script>")),
        "Parse error: '<fx:Script>' is not allowed to follow ''."
    );
}

#[test]
fn trailing_text_is_content_in_trailing_section() {
    // Xerces `ContentIllegalInTrailingMisc` (trailing Misc): character
    // data after the root element, distinct from trailing markup.
    assert_eq!(
        err_text(&format!("<s:Application {SPARK}/>hello")),
        "Content is not allowed in trailing section."
    );
}

#[test]
fn wrong_mxml_namespace_root_rejected() {
    // `checkMxmlNamespace` (`InterfaceCompiler.java:667-678`): a root in
    // the MXML 1 macromedia namespace is rejected file-level, before
    // base-class resolution (`WrongMXMLNamespace`, catalog :438).
    let doc = parse("<s:Application xmlns:s=\"http://www.macromedia.com/2003/mxml\"/>")
        .expect("generic root parses");
    let err = flex_mxml::generate(&doc, &flex_mxml::GenOptions::new("", "Main")).unwrap_err();
    assert_eq!(
        err.to_string(),
        "unsupported MXML namespace found ('http://www.macromedia.com/2003/mxml'). \
         Please use the MXML namespace 'http://ns.adobe.com/mxml/2009' for MXML 2 source code."
    );
}

#[test]
fn model_text_then_element_is_invalid_token() {
    // `parseModel` (`Grammar.jj:431-453`): one `<CDATA>` token XOR
    // element children — character data first locks the CDATA arm.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\">hello<foo>bar</foo></fx:Model></fx:Declarations>"
        )),
        "Parse error: '<foo>' is not allowed to follow 'hello'."
    );
}

#[test]
fn model_element_then_text_is_invalid_token() {
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\"><foo>bar</foo>hello</fx:Model></fx:Declarations>"
        )),
        "Parse error: 'hello' is not allowed to follow '</foo>'."
    );
}

#[test]
fn model_cdata_then_plain_text_is_invalid_token() {
    // A CDATA section and a following plain run are separate scanner
    // tokens (`MxmlScanner.java:755-832` coalescing): the second text
    // token follows the first.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\"><![CDATA[a]]>b</fx:Model></fx:Declarations>"
        )),
        "Parse error: 'b' is not allowed to follow 'a'."
    );
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\">a<![CDATA[b]]></fx:Model></fx:Declarations>"
        )),
        "Parse error: 'b' is not allowed to follow 'a'."
    );
    // Position: a plain run right after a CDATA section reports the
    // closing `>` column (one before the run's first character).
    let source = app(
        "<fx:Declarations><fx:Model id=\"m\"><![CDATA[a]]>b</fx:Model></fx:Declarations>",
    );
    let err = parse(&source).expect_err("second text token must be rejected");
    match err {
        flex_mxml::ParseError::InvalidToken {
            parent,
            child,
            line,
            col,
        } => {
            assert_eq!((parent.as_str(), child.as_str()), ("a", "b"));
            assert_eq!(line, 1);
            let b_index = source.find("]]>b").expect("marker") + 3;
            assert_eq!(col as usize, b_index, "col at the CDATA closing >");
        }
        other => panic!("expected InvalidToken, got {other:?}"),
    }
}

#[test]
fn model_mixed_images_are_raw_and_entity_coalesced() {
    // Token images keep surrounding whitespace and decoded entities
    // (`a&amp;b` coalesces into one character-data token).
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\">a&amp;b<foo>x</foo></fx:Model></fx:Declarations>"
        )),
        "Parse error: '<foo>' is not allowed to follow 'a&b'."
    );
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Model id=\"m\">  hello  <foo>x</foo></fx:Model></fx:Declarations>"
        )),
        "Parse error: '<foo>' is not allowed to follow '  hello  '."
    );
}

#[test]
fn model_whitespace_around_elements_parses() {
    // Whitespace-only character data carries no CDATA token.
    parse(&app(
        "<fx:Declarations><fx:Model id=\"m\">\n<foo>bar</foo>\n</fx:Model></fx:Declarations>",
    ))
    .expect("whitespace-only runs do not lock the CDATA arm");
}

#[test]
fn xml_and_request_arguments_mixing_is_invalid_token() {
    // `parseXML`/`parseXMLList` (`Grammar.jj:455-495`),
    // `parseRequest` (`:838-861`) and `parseArguments` (`:760-784`)
    // share the exclusive CDATA alternative.
    assert_eq!(
        err_text(&app("<fx:XML id=\"x\">hello<a>1</a></fx:XML>")),
        "Parse error: '<a>' is not allowed to follow 'hello'."
    );
    assert_eq!(
        err_text(&app("<fx:XMLList id=\"x\"><a>1</a>hello</fx:XMLList>")),
        "Parse error: 'hello' is not allowed to follow '</a>'."
    );
    assert_eq!(
        err_text(&app(
            "<mx:HTTPService id=\"s\" url=\"u\"><mx:request>hello<a>1</a></mx:request></mx:HTTPService>"
        )),
        "Parse error: '<a>' is not allowed to follow 'hello'."
    );
    assert_eq!(
        err_text(&app(
            "<mx:RemoteObject id=\"r\" destination=\"d\"><mx:method name=\"m\"><mx:arguments>hello<a>1</a></mx:arguments></mx:method></mx:RemoteObject>"
        )),
        "Parse error: '<a>' is not allowed to follow 'hello'."
    );
}

#[test]
fn language_root_position_skips_prolog() {
    // The InvalidToken position is the SAX locator just past the root
    // start tag (`MxmlScanner.assignTokenPosition`), even when an XML
    // declaration precedes the root.
    let tag = format!("<fx:Library {FX}/>");
    let source = format!("<?xml version=\"1.0\"?>\n{tag}");
    let err = parse(&source).expect_err("language-tag root must be rejected");
    match err {
        flex_mxml::ParseError::InvalidToken {
            parent,
            child,
            line,
            col,
        } => {
            assert_eq!(parent, "");
            assert_eq!(child, "<fx:Library>");
            assert_eq!(line, 2);
            assert_eq!(col, u32::try_from(tag.len()).unwrap() + 1);
        }
        other => panic!("expected InvalidToken, got {other:?}"),
    }
}

#[test]
fn binding_in_declarations_reports_builder_rule() {
    // `DocumentBuilder.java:767` (`LanguageNodeInDeclarationError`,
    // `compiler_en.properties:203`): the grammar admits `parseBinding`
    // under `parseFacelessComponent`, the builder rejects it there.
    assert_eq!(
        err_text(&app(
            "<fx:Declarations><fx:Binding source=\"a\" destination=\"b\"/></fx:Declarations>"
        )),
        "'<fx:Binding>' must be a child of the root tag."
    );
}
