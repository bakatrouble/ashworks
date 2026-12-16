//! DOM-equivalence pins for the genco-xml `fx:XML` serializer
//! (FLEX-30 genco adoption): generated literals parse to the
//! same trees as the authored content (element/attr structure,
//! text exact), across e4x/XMLList/XMLNode declaration forms.

use flex_mxml::{GenOptions, generate, parse};

const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const S: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";

fn canon(node: roxmltree::Node<'_, '_>) -> String {
    use roxmltree::NodeType;
    match node.node_type() {
        NodeType::Element => {
            let mut attrs: Vec<String> = node
                .attributes()
                .map(|a| {
                    format!(
                        "{:?}={:?}",
                        roxmltree::ExpandedName::from((a.namespace().unwrap_or(""), a.name())),
                        a.value()
                    )
                })
                .collect();
            attrs.sort();
            let kids: String = node.children().map(canon).collect();
            format!("{:?}[{}]({kids})", node.tag_name(), attrs.join(","))
        }
        // Whitespace-only text is layout: the flex-mxml DOM drops
        // it between elements, so the oracle ignores it on both
        // sides. Non-whitespace text compares exact.
        NodeType::Text if node.text().unwrap_or("").trim().is_empty() => String::new(),
        NodeType::Text => format!("T{:?}", node.text().unwrap_or("")),
        _ => String::new(),
    }
}

/// Canonical tree of a fragment (wrapped in one root element;
/// a sole element child unwraps so single-root serializations
/// compare directly).
fn canon_fragment(fragment: &str) -> String {
    let wrapped = format!("<r>{fragment}</r>");
    let doc = match roxmltree::Document::parse(&wrapped) {
        Ok(doc) => doc,
        Err(e) => panic!("fragment parses: {e}"),
    };
    let root = doc.root_element();
    let elements: Vec<_> = root
        .children()
        .filter(roxmltree::Node::is_element)
        .collect();
    let has_text = root
        .children()
        .any(|c| c.is_text() && !c.text().unwrap_or("").trim().is_empty());
    if elements.len() == 1 && !has_text {
        canon(elements[0])
    } else {
        canon(root)
    }
}

/// Canonical tree of a whole serialized document.
fn canon_document(serialized: &str) -> String {
    let doc =
        roxmltree::Document::parse(serialized).unwrap_or_else(|e| panic!("serialized parses: {e}"));
    canon(doc.root_element())
}

fn generate_doc(xml_decl: &str) -> String {
    let src = format!(
        "<s:Application {S} {FX}><fx:Declarations>{xml_decl}</fx:Declarations></s:Application>"
    );
    let doc = parse(&src).unwrap_or_else(|e| panic!("mxml parses: {e}"));
    generate(&doc, &GenOptions::new("", "XmlGenco"))
        .unwrap_or_else(|e| panic!("generates: {e:?}"))
        .code
}

/// Extract the `var temp : XML = <expr>;` expression text
/// (indentation-tolerant: the assignment line that follows
/// carries the statement terminator's `;`).
fn temp_expr(code: &str, ty: &str, id: &str) -> String {
    let marker = format!("var temp : {ty} = ");
    let start = code
        .find(&marker)
        .unwrap_or_else(|| panic!("temp decl present"))
        + marker.len();
    let assign = format!("{id} = temp;");
    let assign_at = match code[start..].find(&assign) {
        Some(i) => start + i,
        None => panic!("temp assignment present"),
    };
    let end = code[..assign_at]
        .rfind(";\n")
        .unwrap_or_else(|| panic!("temp statement terminator"));
    code[start..end].to_string()
}

#[test]
fn e4x_serialization_matches_source_tree() {
    let content = "<root a=\"1\"><child>text</child><empty/></root>";
    let code = generate_doc(&format!("<fx:XML id=\"x\">{content}</fx:XML>"));
    let serialized = temp_expr(&code, "XML", "x");
    assert_eq!(canon_document(&serialized), canon_fragment(content));
    // Simple content is byte-identical to the manual writer's form.
    assert_eq!(
        serialized,
        "<root a=\"1\"><child>text</child><empty></empty></root>"
    );
}

#[test]
fn entities_and_cdata_round_trip_through_dom() {
    let content = "<root a=\"x &amp; &quot;y&quot;\">a &lt; b &amp; c</root>";
    let code = generate_doc(&format!("<fx:XML id=\"x\">{content}</fx:XML>"));
    let serialized = temp_expr(&code, "XML", "x");
    assert_eq!(canon_document(&serialized), canon_fragment(content));

    let cdata = "<root><![CDATA[raw <notag> & stuff]]></root>";
    let code = generate_doc(&format!("<fx:XML id=\"x\">{cdata}</fx:XML>"));
    let serialized = temp_expr(&code, "XML", "x");
    assert_eq!(canon_document(&serialized), canon_fragment(cdata));
}

#[test]
fn whitespace_text_is_preserved() {
    let content = "<root>\n  <a>1</a>\n  <b x=\"1\">t</b>\n</root>";
    let code = generate_doc(&format!("<fx:XML id=\"x\">{content}</fx:XML>"));
    let serialized = temp_expr(&code, "XML", "x");
    assert_eq!(canon_document(&serialized), canon_fragment(content));
}

#[test]
fn xmllist_serialization_matches_source_tree() {
    let content = "<i>one</i><i attr=\"&amp;\">two</i>";
    let code = generate_doc(&format!("<fx:XMLList id=\"l\">{content}</fx:XMLList>"));
    let expr = temp_expr(&code, "XMLList", "l");
    let inner = expr
        .strip_prefix("<>")
        .and_then(|s| s.strip_suffix("</>"))
        .unwrap_or_else(|| panic!("XMLList literal wrapper"));
    assert_eq!(canon_fragment(inner), canon_fragment(content));
}

#[test]
fn xmlnode_format_path_matches_source_tree() {
    let content = "<root a=\"&quot;q&quot;\">body</root>";
    let code = generate_doc(&format!(
        "<fx:XML id=\"x\" format=\"xml\">{content}</fx:XML>"
    ));
    let expr = temp_expr(&code, "flash.xml.XMLNode", "x");
    // createXMLDocument("<fixup-escaped>").firstChild — extract
    // the string literal honoring backslash escapes.
    let first_quote = expr
        .find('"')
        .unwrap_or_else(|| panic!("document string literal"));
    let mut unescaped = String::new();
    let mut escaped = false;
    for ch in expr[first_quote + 1..].chars() {
        if escaped {
            unescaped.push(if ch == 'n' { '\n' } else { ch });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            break;
        } else {
            unescaped.push(ch);
        }
    }
    assert_eq!(canon_document(&unescaped), canon_fragment(content));
}
