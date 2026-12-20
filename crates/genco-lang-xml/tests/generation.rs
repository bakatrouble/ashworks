use genco::quote;
use genco_lang_xml::{Attribute, Element, EmptyElement, Interpolated, Part, Text};
use quick_xml::{Reader, events::Event};

#[test]
fn nested_elements_escape_text_and_attribute_values() {
    let child: genco_lang_xml::Tokens = Element::tokens(
        "child",
        &[Attribute {
            name: "value",
            value: "\"<&\t\n\r",
        }],
        &Text::tokens("a < b & c > d\r"),
    );
    let empty = EmptyElement::tokens("empty", &[]);
    let mut body = genco_lang_xml::Tokens::new();
    body.append(child);
    body.append(empty);
    let output = Element::tokens("root", &[], &body).to_string().unwrap();
    assert_eq!(
        output,
        "<root><child value=\"&quot;&lt;&amp;&#x9;&#xA;&#xD;\">a &lt; b &amp; c &gt; d&#xD;</child><empty/></root>"
    );
    let mut reader = Reader::from_str(&output);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).expect("well-formed XML") {
            Event::Eof => break,
            _ => buf.clear(),
        }
    }
}

#[test]
fn interpolation_preserves_expression_tokens() {
    let expression: genco_lang_xml::Tokens = quote!(value + 1);
    let output = Interpolated::tokens(&[
        Part::Markup("<item>"),
        Part::Expression(&expression),
        Part::Markup("</item>"),
    ]);
    assert_eq!(output.to_string().unwrap(), "<item>{value + 1}</item>");
}

#[test]
fn standalone_xml_language_quotes_attribute_values() {
    let tokens: genco_lang_xml::Tokens = quote!($(genco::tokens::quoted("\"<&\n")));
    assert_eq!(tokens.to_string().unwrap(), "\"&quot;&lt;&amp;&#xA;\"");
    let body: genco_lang_xml::Tokens = Text::tokens("content");
    let output = Element::tokens("root", &[], &body);
    assert_eq!(output.to_file_string().unwrap(), "<root>content</root>\n");
}

#[test]
fn text_is_a_composable_genco_language_item() {
    let value = genco_lang_xml::Text("<a & b>".to_owned());
    let tokens: genco_lang_xml::Tokens = quote!(<root>$(&value)</root>);
    assert_eq!(
        tokens.to_string().unwrap(),
        "<root>&lt;a &amp; b&gt;</root>"
    );
    let mut by_reference = genco_lang_xml::Tokens::new();
    by_reference.append(&value);
    assert_eq!(by_reference.to_string().unwrap(), "&lt;a &amp; b&gt;");
}

#[test]
fn standalone_nodes_are_composable_language_items() {
    let body: genco_lang_xml::Tokens = quote!($(genco_lang_xml::Text("one & two".to_owned())));
    let child = Element::new("child", &[], &body);
    let empty = EmptyElement::new("empty", &[]);
    let result: genco_lang_xml::Tokens = quote!(<root>$child$empty</root>);
    assert_eq!(result.iter_lang().count(), 2);
    assert_eq!(
        result.to_string().unwrap(),
        "<root><child>one &amp; two</child><empty/></root>"
    );
}

#[test]
fn standalone_element_formats_current_owned_attributes() {
    let mut element = genco_lang_xml::Element {
        name: "item".into(),
        attributes: vec![genco_lang_xml::OwnedAttribute {
            name: "key".into(),
            value: "before".into(),
        }],
        body: Text::tokens("body"),
    };
    element.attributes[0].value = "<&\"".into();
    let result: genco_lang_xml::Tokens = quote!($element);
    assert_eq!(
        result.to_string().unwrap(),
        "<item key=\"&lt;&amp;&quot;\">body</item>"
    );
}
