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

use flex_mxml::{parse, parse_all};

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

fn app(inner: &str) -> String {
    format!("<s:Application {SPARK} {FX} {MX}>{inner}</s:Application>")
}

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

#[test]
fn duplicate_attribute_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button id=\"a\" id=\"b\"/>")),
        "Attribute \"id\" was already specified for element \"s:Button\"."
    );
}

#[test]
fn open_quote_expected_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button width=100/>")),
        "Open quote is expected for attribute \"width\" associated with an  element type  \"s:Button\"."
    );
}

#[test]
fn attribute_lt_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button label=\"a < b\"/>")),
        "The value of attribute \"label\" associated with an element type \"s:Button\" must not contain the '<' character."
    );
}

#[test]
fn undeclared_entity_in_attribute_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button label=\"&nope;\"/>")),
        "The entity \"nope\" was referenced, but not declared."
    );
}

#[test]
fn bare_ampersand_in_attribute_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button label=\"a & b\"/>")),
        "The entity name must immediately follow the '&' in the entity reference."
    );
}

#[test]
fn entity_without_semicolon_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button label=\"&amp\"/>")),
        "The reference to entity \"amp\" must end with the ';' delimiter."
    );
}

#[test]
fn charref_without_semicolon_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button label=\"&#65\"/>")),
        "The character reference must end with the ';' delimiter."
    );
}

#[test]
fn invalid_charref_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button label=\"&#0;\"/>")),
        "Character reference \"&#0\" is an invalid XML character."
    );
}

#[test]
fn undeclared_entity_in_text_is_rejected() {
    assert_eq!(
        err_text(&app("<s:Label>a &nope; b</s:Label>")),
        "The entity \"nope\" was referenced, but not declared."
    );
}

#[test]
fn bad_hex_charref_in_text_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Label>&#xZZ;</s:Label>")),
        "A hexadecimal representation must immediately follow the \"&#x\" in a character reference."
    );
}

#[test]
fn unclosed_root_at_eof_matches_xerces() {
    assert_eq!(
        err_text(&format!("<s:Application {SPARK} {FX} {MX}>")),
        "XML document structures must start and end within the same entity."
    );
}

#[test]
fn eof_mid_tag_matches_xerces() {
    assert_eq!(
        err_text(&format!("<s:Application {SPARK}><s:Button id=\"b\"")),
        "XML document structures must start and end within the same entity."
    );
}

#[test]
fn cdata_before_root_is_markup_in_prolog() {
    // Xerces `MarkupNotRecognizedInProlog` in the prolog Misc section.
    assert_eq!(
        err_text(&format!("<![CDATA[x]]><s:Application {SPARK}/>")),
        "The markup in the document preceding the root element must be well-formed."
    );
}

#[test]
fn double_hyphen_in_comment_is_rejected() {
    assert!(parse(&app("<!-- a -- b --><s:Button id=\"b\"/>")).is_err());
    assert_eq!(
        err_text(&app("<!-- a -- b --><s:Button id=\"b\"/>")),
        "The string \"--\" is not permitted within comments."
    );
}

#[test]
fn xml_pi_inside_content_is_rejected() {
    // Reserved PI target anywhere but offset 0 (`WhitespaceBeforePI`,
    // `InterfaceCompiler.java:610-616`).
    assert_eq!(
        err_text(&app("<?xml version=\"1.0\"?><s:Button/>")),
        "Whitespace is not allowed before an XML Processing Instruction (<? ... ?>)."
    );
}

#[test]
fn undeclared_element_prefix_is_rejected() {
    assert_eq!(
        err_text(&app("<foo:Bar/>")),
        "The prefix \"foo\" for element \"foo:Bar\" is not bound."
    );
}

#[test]
fn invalid_element_name_digit_is_rejected() {
    // `MarkupNotRecognizedInContent` remapped to
    // `InvalidCharacterOrMarkup` (`InterfaceCompiler.java:603-609`).
    assert_eq!(
        err_text(&app("<123/>")),
        "Invalid character or markup found. Try surrounding your code with a CDATA block."
    );
}

#[test]
fn end_tag_with_attributes_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button id=\"b\"></s:Button foo=\"1\">")),
        "The end-tag for element type \"s:Button\" must end with a '>' delimiter."
    );
}

#[test]
fn slash_space_gt_matches_xerces() {
    assert_eq!(
        err_text(&app("<s:Button id=\"b\" / >")),
        "Element type \"s:Button\" must be followed by either attribute specifications, \">\" or \"/>\"."
    );
}

#[test]
fn invalid_xml_char_in_text_is_rejected() {
    assert_eq!(
        err_text(&app("<s:Label>a\u{1}b</s:Label>")),
        "An invalid XML character (Unicode: 0x1) was found in the element content of the document."
    );
}

#[test]
fn arguments_cdata_parses() {
    // `parseArguments` (`Grammar.jj:760-784`) admits a CDATA child; the
    // scalar-only rejection is a builder rule downstream of the parser.
    let doc = parse(&app(
        "<fx:Declarations><mx:RemoteObject id=\"r\"><mx:method name=\"m\">\
         <mx:arguments>hello</mx:arguments></mx:method></mx:RemoteObject></fx:Declarations>",
    ))
    .expect("CDATA in arguments must parse");
    assert!(doc.dump().contains("Arguments"), "{}", doc.dump());
}

#[test]
fn model_primitive_child_parses() {
    // `parseModel` admits `parsePrimitive` children (`Grammar.jj:441`).
    let doc = parse(&app(
        "<fx:Declarations><fx:Model id=\"m\"><fx:String>x</fx:String></fx:Model></fx:Declarations>",
    ))
    .expect("primitive in model must parse");
    assert!(doc.dump().contains("Model"), "{}", doc.dump());
}

#[test]
fn array_design_layer_child_parses() {
    // `parseArray` admits `parseDesignLayer` (`Grammar.jj:507`).
    let doc = parse(&app(
        "<fx:Declarations><fx:Array id=\"a\"><fx:DesignLayer><s:Button/></fx:DesignLayer></fx:Array></fx:Declarations>",
    ))
    .expect("design layer in array must parse");
    assert!(doc.dump().contains("Array"), "{}", doc.dump());
}

#[test]
fn stray_service_tag_is_generic_component() {
    // `MxmlScanner.findElementType` (`MxmlScanner.java:285-296`): in the
    // Flex2 lex state, operation/request/method/arguments tokens are
    // downgraded to START_ELEMENT (the builder then cannot resolve
    // `<mx:operation>`), so the parser sees a generic component.
    let doc = parse(&app("<mx:operation name=\"o\"/>")).expect("generic component must parse");
    let dump = doc.dump();
    assert!(dump.contains("mx:operation"), "{dump}");
}

#[test]
fn parse_all_reports_invalid_token_once() {
    // Recovery still surfaces the grammar diagnostic (once) for a
    // single restricted-production violation.
    let errors = parse_all(&app("<fx:Declarations>hello</fx:Declarations>")).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].to_string(),
        "Parse error: 'hello' is not allowed to follow '<fx:Declarations>'."
    );
}
