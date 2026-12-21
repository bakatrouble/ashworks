//! Shared `catalog.xml` emission primitives for the two
//! builders (`catalog::render` fresh-compile and
//! `render::render_export_catalog` re-export), respelled
//! through genco-xml (user decision 2026-12-16).
//!
//! Every element is a printer element formatted with the
//! spaced style (`empty_element_space`,
//! double-quoted attributes): one space before `/>`, no space
//! before `=`/`>` of a tag, no trailing spaces. Layout
//! whitespace between container children is `Text` content, so
//! the document keeps the reference indentation (2 spaces per
//! level, one element per line). The Java `CatalogWriter`
//! spellings the pre-respell writers emitted (`encoding
//! ="utf-8"`, per-attribute trailing spaces, `" /> \n"` lines,
//! the digest line's three spaces) normalize away; the golden
//! harness `canon_catalog` tag-spacing mask equates the two
//! spellings, and the structure-equivalence tests in
//! `tests/unit/catalog_writer.rs` / `export.rs` pin identical
//! XML structure (elements, attribute order/values, text).
//! Attribute values are XML-escaped on emit where the manual
//! builders interpolated them raw, so values containing
//! `&`/`<`/`"` now serialize to parseable XML with the same
//! parsed meaning. Orchestration that legitimately differs
//! (element ordering, feature/component conditions, component
//! attribute sets) stays with the callers.

use ash_ast::xml::{XmlNode, XmlRange};
use ash_print::xml::{XmlPrintOptions, element, empty_element, print_nodes, text};

/// One generated catalog fragment: a node sequence (a single
/// element for every helper below).
pub(super) type Tokens = Vec<XmlNode<String>>;

fn options() -> XmlPrintOptions {
    let mut options = XmlPrintOptions::standalone();
    options.empty_element_space = true;
    options
}

fn hole(_: &String) -> ash_doc_ir::Doc {
    ash_doc_ir::Doc::empty()
}

/// One owned `(name, value)` attribute pair for [`container`]
/// and [`empty`]; values are passed unescaped (the printer
/// escapes them on emit).
pub(super) type Attr = (String, String);

/// Build one attribute pair.
pub(super) fn pair(name: &str, value: &str) -> Attr {
    (name.to_owned(), value.to_owned())
}

fn attributes(attrs: &[Attr]) -> Vec<(&str, &str)> {
    attrs
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

/// Empty element (`<name … />`) as tokens.
pub(super) fn empty(name: &str, attrs: &[Attr]) -> Tokens {
    vec![empty_element(name, &attributes(attrs), &options())]
}

/// Paired element whose children each sit on their own line at
/// `child_depth` (2 spaces per level), closing tag on its own
/// line one level up. An empty `children` yields the paired
/// `<name>\n<indent></name>` shape the manual builders wrote
/// for empty sections.
pub(super) fn container(
    name: &str,
    attrs: &[Attr],
    children: &[Tokens],
    child_depth: usize,
) -> Tokens {
    let mut body: Vec<XmlNode<String>> = Vec::new();
    for child in children {
        body.push(text(&format!("\n{}", "  ".repeat(child_depth))));
        body.extend(child.iter().cloned());
    }
    body.push(text(&format!("\n{}", "  ".repeat(child_depth - 1))));
    vec![element(name, &attributes(attrs), body, &options())]
}

/// Whole catalog document: declaration line, then the `<swc>`
/// root holding `sections` in order. Formatted with the
/// genco spaced style and a final newline.
pub(super) fn document(sections: &[Tokens]) -> String {
    let mut nodes: Vec<XmlNode<String>> = vec![
        XmlNode::Pi {
            text: "xml version=\"1.0\" encoding=\"utf-8\"".to_string(),
            span: XmlRange::ZERO,
        },
        text("\n"),
    ];
    nodes.extend(container(
        "swc",
        &[pair("xmlns", "http://www.adobe.com/flash/swccatalog/9")],
        sections,
        1,
    ));
    let mut out = print_nodes(&nodes, &hole, &options()).render(&ash_doc_ir::RenderOptions {
        max_width: usize::MAX,
        ..ash_doc_ir::RenderOptions::default()
    });
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// `<versions>` block; the flex `minimumSupportedVersion` is
/// the only caller-varying value (`"3.0.0"` fresh-compile,
/// the catalog's recorded minimum or `"null"` on re-export).
pub(super) fn versions(minimum: &str) -> Tokens {
    container(
        "versions",
        &[],
        &[
            empty("swc", &[pair("version", "1.2")]),
            empty(
                "flex",
                &[
                    pair("version", "4.16.1"),
                    pair("build", "20171115"),
                    pair("minimumSupportedVersion", minimum),
                ],
            ),
        ],
        2,
    )
}

/// Feature bits for [`features`], in `CatalogWriter` emission
/// order.
pub(super) const F_DEBUG: u8 = 1 << 0;
pub(super) const F_SCRIPT_DEPS: u8 = 1 << 1;
pub(super) const F_EXTERNAL_DEPS: u8 = 1 << 2;
pub(super) const F_COMPONENTS: u8 = 1 << 3;
pub(super) const F_FILES: u8 = 1 << 4;

/// `<features>` block in `CatalogWriter` order; callers pass
/// the conditions their path computes (the fresh-compile
/// builder never sets debug/external-deps).
pub(super) fn features(flags: u8) -> Tokens {
    let mut children = Vec::new();
    for (bit, name) in [
        (F_DEBUG, "feature-debug"),
        (F_SCRIPT_DEPS, "feature-script-deps"),
        (F_EXTERNAL_DEPS, "feature-external-deps"),
        (F_COMPONENTS, "feature-components"),
        (F_FILES, "feature-files"),
    ] {
        if flags & bit != 0 {
            children.push(empty(name, &[]));
        }
    }
    container("features", &[], &children, 2)
}

/// `<library path="…">` element holding the given children
/// (scripts, then optional metadata, then digests).
pub(super) fn library(path: &str, children: &[Tokens]) -> Tokens {
    container("library", &[pair("path", path)], children, 3)
}

/// `<script name mod signatureChecksum?>` element holding its
/// def/dep children; the optional checksum attribute is
/// omitted when unset (both builders).
pub(super) fn script(
    name: &str,
    modtime: i64,
    signature: Option<i64>,
    children: &[Tokens],
) -> Tokens {
    let mut attrs = vec![pair("name", name), pair("mod", &modtime.to_string())];
    if let Some(sig) = signature {
        attrs.push(pair("signatureChecksum", &sig.to_string()));
    }
    container("script", &attrs, children, 4)
}

/// `<def id="…" />` element.
pub(super) fn def(id: &str) -> Tokens {
    empty("def", &[pair("id", id)])
}

/// `<dep id="…" type="…" />` element (the export builder
/// passes `"null"` for a typeless dep, the fresh builder the
/// recorded kind).
pub(super) fn dep(id: &str, ty: &str) -> Tokens {
    empty("dep", &[pair("id", id), pair("type", ty)])
}

/// `<metadata name="…" />` element.
pub(super) fn metadata(name: &str) -> Tokens {
    empty("metadata", &[pair("name", name)])
}

/// `<digest type signed value />` element.
pub(super) fn digest(ty: &str, signed: &str, value: &str) -> Tokens {
    empty(
        "digest",
        &[
            pair("type", ty),
            pair("signed", signed),
            pair("value", value),
        ],
    )
}

/// `<file path="…" mod="…" />` element.
pub(super) fn file(path: &str, modtime: i64) -> Tokens {
    empty(
        "file",
        &[pair("path", path), pair("mod", &modtime.to_string())],
    )
}
