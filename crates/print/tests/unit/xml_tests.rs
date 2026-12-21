//! XML printer: standalone round-trips through the extracted
//! scanner, E4X-default escaping, generation builders, and the
//! document-fragment composition helpers.

use ash_ast::xml::{XmlDoc, XmlName, XmlNode, XmlQName, XmlRange};
use ash_doc_ir::{Doc, RenderOptions};
use ash_print::xml::{
    XmlPrintOptions, element_doc, empty_element, empty_element_doc, print_doc, print_node,
    print_node_with_options, print_nodes, raw, text,
};
use ash_xml::{XmlCode, XmlProbe, parse_document, scan_xml};

fn render_standalone(doc: &XmlDoc<XmlCode>) -> String {
    print_doc_with(doc, &XmlPrintOptions::standalone())
}

fn print_doc_with(doc: &XmlDoc<XmlCode>, options: &XmlPrintOptions) -> String {
    ash_print::xml::print_doc_with_options(
        doc,
        false,
        &|code| Doc::text(code.text.clone()),
        options,
    )
    .render(&RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    })
}

fn hole(_: &String) -> Doc {
    Doc::empty()
}

#[test]
fn standalone_document_round_trips_byte_exact() {
    let src = "<?xml version=\"1.0\"?>\n<!DOCTYPE greeting>\n<a x=\"1 &amp; 2\">hi &lt;there&gt; &amp; <![CDATA[raw <>&]]><!--n--><?pi d?></a>\n";
    let doc = parse_document(src).expect("parse");
    assert_eq!(render_standalone(&doc), src);
}

#[test]
fn standalone_escaping_matches_plain_xml_generation() {
    // Text: & < > CR encoded; braces/backslash literal.
    // Attrs: additionally <, tab/newline/CR and the quote.
    let node = ash_print::xml::element::<String>(
        "a",
        &[("x", "v\t<&>\"'\\u0041 {b}")],
        vec![text("t\r<&>\\u0041 {b}")],
        &XmlPrintOptions::standalone(),
    );
    let out = print_node_with_options(&node, &hole, &XmlPrintOptions::standalone()).render(
        &RenderOptions {
            max_width: usize::MAX,
            ..RenderOptions::default()
        },
    );
    assert_eq!(
        out,
        "<a x=\"v&#x9;&lt;&amp;&gt;&quot;'\\u0041 {b}\">t&#xD;&lt;&amp;&gt;\\u0041 {b}</a>"
    );
}

#[test]
fn e4x_default_escaping_is_unchanged() {
    // Braces and \uXXXX-leading backslashes encode; `>` stays raw.
    let node = XmlNode::Element(Box::new(ash_ast::xml::XmlElement {
        name: XmlName::Named(XmlQName::from_written("a")),
        attrs: vec![],
        children: vec![text::<String>("{x} \\u0041 >")],
        self_closing: false,
        close_name: Some(XmlName::Named(XmlQName::from_written("a"))),
        recovered: false,
        span: XmlRange::ZERO,
    }));
    let out = print_node(&node, &hole).render(&RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    assert_eq!(out, "<a>&#123;x&#125; \\u005cu0041 ></a>");
}

#[test]
fn recovered_unclosed_and_fragment_shapes_print_as_written() {
    let mismatched = parse_document("<a><b>x</a>").expect("parse");
    // Standalone print preserves the written close/fallback shapes.
    let out = print_node_with_options(
        &mismatched.root,
        &|code: &XmlCode| Doc::text(code.text.clone()),
        &XmlPrintOptions::standalone(),
    )
    .render(&RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    assert_eq!(out, "<a><b>x</a></>");

    let fragment = XmlDoc {
        root: XmlNode::Fragment(Box::new(ash_ast::xml::XmlFragment {
            children: vec![text::<String>("x")],
            close_name: Some(XmlName::Empty),
            recovered: false,
            span: XmlRange::ZERO,
        })),
        span: XmlRange::ZERO,
    };
    let marked = print_doc(&fragment, false, &hole).render(&RenderOptions::default());
    assert_eq!(marked, "<>x</>");
    let bare = ash_print::xml::print_doc_with_options(
        &fragment,
        false,
        &hole,
        &XmlPrintOptions::standalone(),
    )
    .render(&RenderOptions::default());
    assert_eq!(bare, "x");
}

#[test]
fn quote_override_and_empty_element_spacing() {
    let mut options = XmlPrintOptions::standalone();
    options.attribute_quote = Some('\'');
    options.empty_element_space = true;
    let node = empty_element::<String>("e", &[("a", "it's")], &options);
    let out = print_node_with_options(&node, &hole, &options).render(&RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    assert_eq!(out, "<e a='it&apos;s' />");
}

#[test]
fn raw_nodes_and_sequences_print_verbatim() {
    let nodes = vec![
        raw::<String>("<?xml version=\"1.0\"?>"),
        text::<String>("\n"),
        ash_print::xml::element::<String>(
            "a",
            &[],
            vec![raw::<String>("<b>")],
            &XmlPrintOptions::standalone(),
        ),
    ];
    let out = print_nodes(&nodes, &hole, &XmlPrintOptions::standalone()).render(&RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    assert_eq!(out, "<?xml version=\"1.0\"?>\n<a><b></a>");
}

#[test]
fn element_doc_composes_indented_bodies() {
    let body = Doc::concat([
        Doc::indent(Doc::concat([Doc::hardline(), Doc::text("x")])),
        Doc::hardline(),
    ]);
    let doc = element_doc("a", &[], body, &XmlPrintOptions::standalone());
    let out = doc.render(&RenderOptions {
        indent_width: 2,
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    assert_eq!(out, "<a>\n  x\n</a>");

    let empty = empty_element_doc("e", &[("a", "1")], &XmlPrintOptions::standalone());
    assert_eq!(
        empty.render(&RenderOptions {
            max_width: usize::MAX,
            ..RenderOptions::default()
        }),
        "<e a=\"1\"/>"
    );
}

#[test]
fn e4x_probe_prints_through_default_options() {
    let XmlProbe::Xml { doc, is_list, .. } = scan_xml("<a b={v}>t &amp; {w}</a>", 0).expect("scan")
    else {
        panic!("expected literal");
    };
    let out = print_doc(&doc, is_list, &|code: &XmlCode| {
        Doc::text(code.text.clone())
    })
    .render(&RenderOptions {
        max_width: usize::MAX,
        ..RenderOptions::default()
    });
    // Attr hole braces stay; text & re-encodes.
    assert_eq!(out, "<a b={v}>t &amp; {w}</a>");
}
