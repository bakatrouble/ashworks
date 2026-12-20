use genco_lang_xml::{Attribute, AttributeQuote, Element, EmptyElement, FormatOptions, Text};

#[test]
fn defaults_use_double_quotes_compact_empty_elements_and_file_newline() {
    let body = Text::tokens("content");
    let element = Element::tokens(
        "item",
        &[Attribute {
            name: "id",
            value: "one",
        }],
        &body,
    );
    assert_eq!(
        FormatOptions::default().format(&element).expect("format"),
        "<item id=\"one\">content</item>"
    );
    assert_eq!(
        FormatOptions::default()
            .format_file(&element)
            .expect("format"),
        "<item id=\"one\">content</item>\n"
    );
}

#[test]
fn attribute_quote_and_empty_element_space_options_apply() {
    let value = "a'b\"c&\t\n\r";
    let empty = EmptyElement::tokens("item", &[Attribute { name: "key", value }]);
    let options = FormatOptions {
        attribute_quote: AttributeQuote::Single,
        empty_element_space: true,
        ..FormatOptions::default()
    };
    assert_eq!(
        options.format(&empty).expect("format"),
        "<item key='a&apos;b\"c&amp;&#x9;&#xA;&#xD;' />"
    );

    let double = FormatOptions::default().format(&empty).expect("format");
    assert_eq!(double, "<item key=\"a'b&quot;c&amp;&#x9;&#xA;&#xD;\"/>");
}

#[test]
fn final_new_line_option_controls_format_file() {
    let tokens = Text::tokens("content");
    let without = FormatOptions {
        insert_final_new_line: false,
        ..FormatOptions::default()
    }
    .format_file(&tokens)
    .expect("format");
    assert_eq!(without, "content");
    let with = FormatOptions::default()
        .format_file(&tokens)
        .expect("format");
    assert_eq!(with, "content\n");
}
