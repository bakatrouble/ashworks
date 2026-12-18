//! Genco-xml rendering for migrated `toplevel.xml` surfaces
//! (FLEX-32 follow-up 3): record open tags and CDATA tag
//! wrappers. Bodies stay raw text (the CDATA breakout split
//! and tag stream assembly are unchanged); only the tag
//! scaffolding is item-rendered, with the pre-migration
//! manual string as fallback when rendering returns `Err`.
//!
//! Enumerated deltas vs the manual shapes (DOM-equal):
//! - trailing/double spaces before `>` normalize away
//!   (`access='public' >` → `access='public'>`);
//! - `"` inside attribute values is no longer `&quot;`
//!   (attributes are single-quoted here, so it needs no
//!   escape) and tab/newline/CR become `&#x9;`/`&#xA;`/
//!   `&#xD;` instead of raw control characters.
//!
//! See `docs/workflow/asdoc-gencode.md` for the inventory and
//! byte-sensitivity verdict (no fabricated/golden coverage of
//! ASDoc output; expectations are in-repo snapshot tests).

/// Options mirroring the manual emission: single-quoted
/// attribute values (the reference shape `TopLevelGenerator`
/// probed), everything else genco-xml defaults (inert for
/// these items beyond the deltas above).
fn options() -> genco_xml::FormatOptions {
    genco_xml::FormatOptions {
        attribute_quote: genco_xml::AttributeQuote::Single,
        ..genco_xml::FormatOptions::default()
    }
}

fn owned_attrs<'a>(attrs: &'a [(&'a str, String)]) -> Vec<genco_xml::Attribute<'a>> {
    attrs
        .iter()
        .map(|(name, value)| genco_xml::Attribute { name, value })
        .collect()
}

/// Render `<name attrs>body</name>` with a raw (unescaped)
/// body fragment. `None` on render failure.
fn render_element(name: &str, attrs: &[(&str, String)], body: &str) -> Option<String> {
    let mut tokens = genco_xml::Tokens::new();
    tokens.append(body.to_string());
    let element = genco_xml::Element::tokens(name, &owned_attrs(attrs), &tokens);
    options().format(&element).ok()
}

/// [`render_element`] with the manual string as fallback.
pub(super) fn element_or(
    name: &str,
    attrs: &[(&str, String)],
    body: &str,
    fallback: String,
) -> String {
    render_element(name, attrs, body).unwrap_or(fallback)
}

/// Render just the open tag `<name attrs>` (empty-body paired
/// render with the close tag stripped). `None` on failure.
fn render_open(name: &str, attrs: &[(&str, String)]) -> Option<String> {
    let rendered = render_element(name, attrs, "")?;
    rendered
        .strip_suffix(&format!("</{name}>"))
        .map(str::to_string)
}

/// [`render_open`] with the manual open-tag string as fallback.
pub(super) fn open_or(name: &str, attrs: &[(&str, String)], fallback: String) -> String {
    render_open(name, attrs).unwrap_or(fallback)
}

pub(crate) fn append_tag(out: &mut String, name: &str, value: &str) {
    let body = format!("<![CDATA[{}]]>", cdata(value));
    let fallback = format!("<{name}>{body}</{name}>");
    let rendered = crate::asdoc::xml_genco::element_or(name, &[], &body, fallback);
    out.push('\n');
    out.push_str(&rendered);
}

pub(super) fn esc_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn cdata(value: &str) -> String {
    value.replace("]]>", "]]]]><![CDATA[>")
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
