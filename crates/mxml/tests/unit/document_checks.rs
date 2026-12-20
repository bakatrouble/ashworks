//! Document-structure rejection tests (public API only): prolog PI,
//! language-namespace conflicts, inline-component shape, `className`
//! registration, `Definition` names, and external-XML wording.

use flex_mxml::{ParseError, parse, parse_all};

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";

#[test]
fn whitespace_before_xml_pi_rejected() {
    // `InterfaceCompiler.WhitespaceBeforePI`: an `<?xml …?>` PI anywhere
    // but offset 0 errors at the character after the `xml` target.
    let src = format!(" <?xml version='1.0'?>\n<s:Application {SPARK} {FX}/>");
    let err = parse_all(&src).unwrap_err();
    assert_eq!(
        err,
        vec![ParseError::WhitespaceBeforePi { line: 1, col: 7 }]
    );
    assert_eq!(
        err[0].to_string(),
        "Whitespace is not allowed before an XML Processing Instruction (<? ... ?>)."
    );
    // A declaration at offset 0 stays legal.
    let ok = format!("<?xml version=\"1.0\"?>\n<s:Application {SPARK} {FX}/>");
    assert!(parse(&ok).is_ok());
}

#[test]
fn dual_language_namespace_rejected() {
    // `MxmlScanner.ConflictingLanguageVersion`: first language namespace
    // wins; the conflicting declaration errors just past the start tag.
    let src = "<s:Application xmlns:fx='http://ns.adobe.com/mxml/2009' \
              xmlns:s='library://ns.adobe.com/flex/spark' \
              xmlns:old='http://www.adobe.com/2006/mxml'><s:Button label='x'/></s:Application>";
    let err = parse(src).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Only one language namespace must be specified per document. \
         Found 'http://ns.adobe.com/mxml/2009' and 'http://www.adobe.com/2006/mxml'."
    );
}

#[test]
fn inline_second_root_rejected() {
    // `parseInlineComponent` admits exactly one element child.
    let src = format!(
        "<s:Application {SPARK} {FX}><s:List><s:itemRenderer><fx:Component>\n\
         <s:ItemRenderer/>\n<s:ItemRenderer/></fx:Component></s:itemRenderer></s:List></s:Application>"
    );
    let err = parse_all(&src).unwrap_err();
    assert_eq!(err.len(), 1);
    assert_eq!(
        err[0].to_string(),
        "Parse error: '<s:ItemRenderer>' is not allowed to follow '</s:ItemRenderer>'."
    );
}

#[test]
fn inline_class_name_validated() {
    // `ClassNameInvalidActionScriptIdentifier` / `...MoreThanOnce`.
    let bad = format!(
        "<s:Application {SPARK} {FX}><s:List><s:itemRenderer>\
         <fx:Component className='9Bad'><s:ItemRenderer/></fx:Component>\
         </s:itemRenderer></s:List></s:Application>"
    );
    let err = parse_all(&bad).unwrap_err();
    assert_eq!(
        err[0].to_string(),
        "class name must be a valid ActionScript identifier."
    );

    let dup = format!(
        "<s:Application {SPARK} {FX}>\
         <s:List><s:itemRenderer><fx:Component className='Dup'><s:ItemRenderer/></fx:Component></s:itemRenderer></s:List>\
         <s:List><s:itemRenderer><fx:Component className='Dup'><s:ItemRenderer/></fx:Component></s:itemRenderer></s:List>\
         </s:Application>"
    );
    let err = parse_all(&dup).unwrap_err();
    assert_eq!(
        err[0].to_string(),
        "class name specified more than once in document."
    );

    let reserved = format!(
        "<s:Application {SPARK} {FX}><s:List><s:itemRenderer>\
         <fx:Component className='class'><s:ItemRenderer/></fx:Component>\
         </s:itemRenderer></s:List></s:Application>"
    );
    assert!(matches!(
        parse_all(&reserved).unwrap_err()[0],
        ParseError::ClassNameInvalid { .. }
    ));
}

#[test]
fn definition_without_name_rejected() {
    // `DefinitionMustHaveNameError`.
    let src = format!(
        "<s:Application {SPARK} {FX}><fx:Library><fx:Definition>\
         <s:Button label='x'/></fx:Definition></fx:Library></s:Application>"
    );
    let err = parse_all(&src).unwrap_err();
    assert_eq!(
        err[0].to_string(),
        "A Definition must have a name attribute."
    );
    let named = format!(
        "<s:Application {SPARK} {FX}><fx:Library><fx:Definition name='MyButton'>\
         <s:Button label='x'/></fx:Definition></fx:Library></s:Application>"
    );
    assert!(parse(&named).is_ok());
}

#[test]
fn external_xml_problem_wording() {
    use flex_mxml::parser::xml_problem;
    assert_eq!(
        xml_problem("<root><a x='1'>text</a><!-- c --></root>"),
        None
    );
    assert_eq!(
        xml_problem("<root><a><b></root>"),
        Some(
            "The element type \"b\" must be terminated by the matching end-tag \"</b>\"."
                .to_string()
        )
    );
    assert_eq!(
        xml_problem("<root><a>"),
        Some("XML document structures must start and end within the same entity.".to_string())
    );
    assert_eq!(
        xml_problem("junk<root/>"),
        Some("Content is not allowed in prolog.".to_string())
    );
}
