//! Java probe adaptations for `compres-lang-probe`,
//! `compres-dom-probe`, `compres-rep-probe`, and `compres-init-probe`:
//! `NodeTypeResolver` primitive mapping, `TypeCompatibility`
//! assignability prerequisite, `CDATANode`/`ScriptNode`/`XMLNode`/
//! `PrimitiveNode` source-file text and child arms,
//! `EventHandler.getDocumentFunctionName` id arm, and
//! `NamedInitializer`'s valid-identifier gate
//! (`NodeTypeResolver.java:55-125`, `TypeCompatibility.java:72-150`,
//! `CDATANode.java:30-65`, `ScriptNode.java:48-75`,
//! `XMLNode.java:48-85`, `PrimitiveNode.java:52-75`,
//! `EventHandler.java:60-95`, `NamedInitializer.java:48-75`).

use flex_mxml::r#gen::{is_assignable_to, is_subclass_of, is_valid_identifier};
use flex_mxml::{Document, GenOptions, Node, PrimitiveKind, generate, parse};

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

fn children_of(node: &Node) -> &[Node] {
    match node {
        Node::Application { children, .. }
        | Node::Component { children, .. }
        | Node::Anonymous { children, .. }
        | Node::Declarations { children, .. }
        | Node::State { children, .. }
        | Node::Array { children, .. }
        | Node::Request { children, .. }
        | Node::HttpService { children, .. }
        | Node::RemoteObject { children, .. }
        | Node::WebService { children, .. }
        | Node::Operation { children, .. }
        | Node::Method { children, .. }
        | Node::Arguments { children, .. }
        | Node::Model { children, .. }
        | Node::Xml { children, .. }
        | Node::XmlList { children, .. }
        | Node::Vector { children, .. }
        | Node::Library { children, .. }
        | Node::Definition { children, .. }
        | Node::Private { children, .. }
        | Node::DesignLayer { children, .. }
        | Node::Reparent { children, .. }
        | Node::InlineComponent { children, .. } => children,
        Node::Script { .. }
        | Node::Style { .. }
        | Node::Metadata { .. }
        | Node::Primitive { .. }
        | Node::Binding { .. }
        | Node::Text(_) => &[],
    }
}

fn find_child<'a>(node: &'a Node, pred: &(dyn Fn(&Node) -> bool + 'a)) -> Option<&'a Node> {
    children_of(node)
        .iter()
        .find(|child| pred(child))
        .or_else(|| children_of(node).iter().find_map(|c| find_child(c, pred)))
}

#[test]
fn primitive_kind_names_match_node_type_resolver_map() {
    // `NodeTypeResolver.primitiveNode`: BooleanNode->booleanType,
    // NumberNode->numberType, IntNode->intType, UIntNode->uintType,
    // StringNode->stringType, ClassNode->classType,
    // FunctionNode->functionType.
    let cases = [
        (PrimitiveKind::String, "String"),
        (PrimitiveKind::Number, "Number"),
        (PrimitiveKind::Int, "int"),
        (PrimitiveKind::UInt, "uint"),
        (PrimitiveKind::Boolean, "Boolean"),
        (PrimitiveKind::Class, "Class"),
        (PrimitiveKind::Function, "Function"),
    ];
    for (kind, name) in cases {
        assert_eq!(kind.as_str(), name);
    }
}

#[test]
fn assignability_identity_star_and_colon_forms() {
    // `TypeCompatibility.checkSingleton` prerequisite
    // `rtype.isAssignableTo(ltype)`: identity and NOTYPE (`*`) always
    // pass; colon/dotted spellings normalize. Subclass test never
    // treats `*` as a supertype (`TypeTable.java:684-714`).
    assert!(is_assignable_to("String", None, "String"));
    assert!(is_assignable_to("String", None, "*"));
    assert!(is_assignable_to(
        "mx.core:UIComponent",
        None,
        "mx.core.UIComponent"
    ));
    assert!(!is_assignable_to("String", None, "Object"));
    assert!(is_subclass_of("String", None, "String"));
    assert!(!is_subclass_of("String", None, "*"));
}

#[test]
fn document_language_namespace_matches_analyzer_accessor() {
    // `WebServiceAnalyzer.getLanguageNamespace` delegates to the
    // document; the Rust `Document` carries the first declared
    // language namespace. (The numeric `getDocumentVersion` arm has
    // no Rust equivalent — see probe-adaptation.md.)
    let doc2009 = parse(&format!("<s:Application {SPARK} {FX}/>")).unwrap();
    assert_eq!(
        doc2009.language_namespace.as_deref(),
        Some("http://ns.adobe.com/mxml/2009")
    );
    let doc2006 = parse(&format!(
        "<mx:Application {MX} xmlns:old=\"http://www.adobe.com/2006/mxml\"/>"
    ))
    .unwrap();
    assert_eq!(
        doc2006.language_namespace.as_deref(),
        Some("http://www.adobe.com/2006/mxml")
    );
}

#[test]
fn script_cdata_and_plain_text_become_script_text() {
    // `ScriptNode.setSourceFile(CDATANode)` + `getText()` returns the
    // single CDATA child's image; a plain (non-CDATA) body is the
    // same text verbatim (`CDATANode.toStartElement` non-CDATA arm).
    for body in [
        "<![CDATA[var x:int = 1;]]>".to_string(),
        "var x:int = 1;".to_string(),
    ] {
        let doc: Document = parse(&format!(
            "<s:Application {SPARK} {FX}><fx:Script>{body}</fx:Script></s:Application>"
        ))
        .unwrap();
        let script =
            find_child(&doc.root, &|n| matches!(n, Node::Script { .. })).expect("script node");
        let Node::Script { text, .. } = script else {
            panic!("script variant");
        };
        assert_eq!(text.trim(), "var x:int = 1;");
    }
}

#[test]
fn primitive_number_text_and_xml_children_counts() {
    // `PrimitiveNode.setSourceFile` exposes the CDATA text as its
    // single child; `XMLNode.setSourceFile(Node[])` exposes the
    // array as children (`getChildCount`/`getChildren`).
    let doc = parse(&format!(
        "<s:Application {SPARK} {FX}><fx:Declarations>\
         <fx:Number id=\"n\">42</fx:Number>\
         <fx:XML id=\"x\"><a>1</a><b>2</b></fx:XML>\
         </fx:Declarations></s:Application>"
    ))
    .unwrap();
    let primitive =
        find_child(&doc.root, &|n| matches!(n, Node::Primitive { .. })).expect("primitive node");
    let Node::Primitive { kind, text, .. } = primitive else {
        panic!("primitive variant");
    };
    assert_eq!(*kind, PrimitiveKind::Number);
    assert_eq!(text.trim(), "42");
    let xml = find_child(&doc.root, &|n| matches!(n, Node::Xml { .. })).expect("xml node");
    assert_eq!(children_of(xml).len(), 2);
}

#[test]
fn named_event_handler_uses_id_chain_arm() {
    // `EventHandler.getDocumentFunctionName` id arm:
    // `"__" + model.id + "_" + event`. The halo descriptor path
    // wires a named child's handler exactly that way. (Anonymous
    // parent-chain/index naming diverges — probe-adaptation.md.)
    let doc = parse(&format!(
        "<mx:VBox {MX}><mx:Button id=\"outer\" label=\"x\" click=\"handler()\"/></mx:VBox>"
    ))
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "EvtChain"))
        .unwrap()
        .code;
    assert!(code.contains("__outer_click"), "{code}");
}

#[test]
fn named_initializer_identifier_gate() {
    // `NamedInitializer.generateAssignExpr`: a valid identifier takes
    // the `base.name = value` arm; anything else (the probe's
    // `"not-valid"`) takes the bracket arm / null return. The Rust
    // gate is `TextParser.isValidIdentifier`: non-empty, identifier
    // chars, not an AS3 reserved word.
    assert!(is_valid_identifier("prop"));
    assert!(is_valid_identifier("_x$1"));
    assert!(!is_valid_identifier("not-valid"));
    assert!(!is_valid_identifier("9lives"));
    assert!(!is_valid_identifier(""));
    assert!(!is_valid_identifier("class"));
}
