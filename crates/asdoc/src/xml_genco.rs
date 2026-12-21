//! Shared-XML-printer rendering for migrated `toplevel.xml`
//! surfaces: record open/close tags, the document root, and
//! CDATA tag wrappers. Record bodies stay raw text (the CDATA
//! breakout split is unchanged, as adjacent CDATA nodes); only
//! the tag scaffolding is tree-rendered.
//!
//! Enumerated deltas vs the manual shapes (DOM-equal):
//! - trailing/double spaces before `>` normalize away
//!   (`access='public' >` → `access='public'>`);
//! - `"` inside attribute values is no longer `&quot;`
//!   (attributes are single-quoted here, so it needs no
//!   escape) and tab/newline/CR become `&#x9;`/`&#xA;`/
//!   `&#xD;` instead of raw control characters.
//!
//! See for the inventory and
//! byte-sensitivity verdict (no fabricated/golden coverage of
//! ASDoc output; expectations are in-repo snapshot tests).

/// Options mirroring the manual emission: single-quoted
/// attribute values (the reference shape `TopLevelGenerator`
/// probed), everything else the standalone printer defaults
/// (inert for these items beyond the deltas above).
fn options() -> ash_print::xml::XmlPrintOptions {
    let mut options = ash_print::xml::XmlPrintOptions::standalone();
    options.attribute_quote = Some('\'');
    options
}

fn owned_attrs<'a>(attrs: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    attrs
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect()
}

/// Render `<name attrs>body</name>` with a raw (unescaped)
/// body fragment.
pub(super) fn render_element(name: &str, attrs: &[(&str, String)], body: &str) -> String {
    render_children(name, attrs, vec![ash_print::xml::raw::<String>(body)])
}

fn render_children(
    name: &str,
    attrs: &[(&str, String)],
    children: Vec<ash_ast::xml::XmlNode<String>>,
) -> String {
    let options = options();
    let node = ash_print::xml::element::<String>(name, &owned_attrs(attrs), children, &options);
    ash_print::xml::print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options)
        .render(&ash_doc_ir::RenderOptions {
            max_width: usize::MAX,
            ..ash_doc_ir::RenderOptions::default()
        })
}

/// Render just the close tag `</name>` (empty-body paired
/// render with the open tag stripped).
pub(super) fn close_tag(name: &str) -> String {
    let rendered = render_element(name, &[], "");
    match rendered.strip_prefix(&format!("<{name}>")) {
        Some(close) => close.to_string(),
        None => rendered,
    }
}

/// Render just the open tag `<name attrs>` (empty-body paired
/// render with the close tag stripped).
pub(super) fn open_tag(name: &str, attrs: &[(&str, String)]) -> String {
    let rendered = render_element(name, attrs, "");
    match rendered.strip_suffix(&format!("</{name}>")) {
        Some(open) => open.to_string(),
        None => rendered,
    }
}

pub(crate) fn append_tag(out: &mut String, name: &str, value: &str) {
    let rendered = render_children(name, &[], cdata_nodes(value));
    out.push('\n');
    out.push_str(&rendered);
}

/// CDATA nodes for one value; an embedded `]]>` splits into
/// adjacent CDATA sections exactly as the manual breakout did.
fn cdata_nodes(value: &str) -> Vec<ash_ast::xml::XmlNode<String>> {
    let pieces: Vec<&str> = value.split("]]>").collect();
    let last = pieces.len() - 1;
    pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            let mut text = String::new();
            if i > 0 {
                text.push('>');
            }
            text.push_str(piece);
            if i < last {
                text.push_str("]]");
            }
            ash_print::xml::cdata::<String>(&text)
        })
        .collect()
}

/// Reference `param_defaults`/`defaultValue` use the literal value:
/// strings lose their quotes (`"hi"` → `hi`).
pub(super) fn xml_default(source_text: &str) -> &str {
    let text = source_text.trim();
    if text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('\'') && text.ends_with('\'')))
    {
        &text[1..text.len() - 1]
    } else {
        text
    }
}
