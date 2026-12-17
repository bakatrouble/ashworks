//! Source-level SVG reference checks (paint/clip/mask/filter
//! `url(#id)` resolution, WebP/mask/filter gates, empty-mask
//! stripping) shared by the emission paths and the embed-check
//! diagnostics. Byte-scan only (no XML parser).

use super::refscan::{
    attr_span, attr_value, defined_ids, mask_definition_nonempty, style_value_span, svg_refs,
    url_fragment,
};
use std::borrow::Cow;
use usvg::Tree;

/// True when the tree carries a mask with renderable content. Java
/// fails every such transcode (`Invalid image layout`, see
/// [`check_transcode_refs`]); an empty mask is ignored by both sides
/// (probed), so emptiness is part of the predicate.
pub(crate) fn tree_has_rendered_mask(group: &usvg::Group) -> bool {
    fn node_has_mask(node: &usvg::Node) -> bool {
        match node {
            usvg::Node::Group(g) => tree_has_rendered_mask(g),
            usvg::Node::Text(t) => t.flattened().children().iter().any(node_has_mask),
            usvg::Node::Path(_) | usvg::Node::Image(_) => false,
        }
    }
    group
        .mask()
        .is_some_and(|m| !m.root().children().is_empty())
        || group.children().iter().any(node_has_mask)
}

/// Java's helpful-NPE message when Batik cannot load an `<image>`
/// href as a document/raster (`SVGOMDocument.getCSSEngine()` on a null
/// `imgDocument`): the JDK's ImageIO path had no WebP decoder, so a
/// WebP image fails the whole transcode (probed exit 2). Shared with
/// the embed-check diagnostics (`embed_check/svg_check.rs`).
pub(crate) const IMG_DOCUMENT_NULL: &str = "Cannot invoke \
     \"org.apache.flex.forks.batik.dom.svg.SVGOMDocument.getCSSEngine()\" \
     because \"imgDocument\" is null";

/// True when the tree carries a WebP image node (Java fails the
/// transcode, see [`IMG_DOCUMENT_NULL`]).
pub(crate) fn tree_has_webp_image(group: &usvg::Group) -> bool {
    fn node_has_webp(node: &usvg::Node) -> bool {
        match node {
            usvg::Node::Group(g) => tree_has_webp_image(g),
            usvg::Node::Text(t) => t.flattened().children().iter().any(node_has_webp),
            usvg::Node::Image(img) => matches!(img.kind(), usvg::ImageKind::WEBP(_)),
            usvg::Node::Path(_) => false,
        }
    }
    group.children().iter().any(node_has_webp)
}

/// Loud gate for `fe*` filters: Java rasterizes the filtered
/// subtree through Batik's offscreen `GraphicContext` paint
/// (`SpriteTranscoder.java` paint → `DefineBitsLossless2`
/// bitmap-fill, probed), but flex-media has no subtree rasterizer
/// (no resvg; the hand-rolled opacity raster covers solid fills
/// only), so emission fails rather than silently dropping the
/// filter and emitting unfiltered vectors. Missing rule: a
/// tusvg/resvg-class subtree rasterizer over `usvg::filter`
/// primitives with Batik pixel-origin sampling.
pub(crate) const FILTER_RASTER_UNSUPPORTED: &str = "SVG filter \
    rasterization not implemented: fe* filters need a subtree \
    rasterizer (GraphicContext offscreen path); flex-media has no \
    resvg/tiny-skia filter pipeline";

/// True when any group carries a resolved `fe*` filter chain.
pub(crate) fn tree_has_filter(group: &usvg::Group) -> bool {
    fn node_has_filter(node: &usvg::Node) -> bool {
        match node {
            usvg::Node::Group(g) => tree_has_filter(g),
            usvg::Node::Text(t) => t.flattened().children().iter().any(node_has_filter),
            usvg::Node::Path(_) | usvg::Node::Image(_) => false,
        }
    }
    !group.filters().is_empty() || group.children().iter().any(node_has_filter)
}

/// Ids of `<mask>` definitions with no element content.
pub(crate) fn empty_mask_ids(xml: &[u8]) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(hit) = lower[from..]
        .windows(5)
        .position(|w| w == b"<mask")
        .map(|p| p + from)
    {
        let gt = lower[hit..]
            .iter()
            .position(|&b| b == b'>')
            .map_or(lower.len(), |p| p + hit + 1);
        let tag = &xml[hit..gt.min(xml.len())];
        let tag_lower = &lower[hit..gt.min(lower.len())];
        if let Some(id_bytes) = attr_value(tag, tag_lower, b"id") {
            let id = String::from_utf8_lossy(id_bytes).into_owned();
            if !mask_definition_nonempty(xml, &id) {
                out.push(id);
            }
        }
        from = gt;
    }
    out
}

/// Remove `mask` presentation attributes (and `style` mask properties)
/// that reference empty masks. Java ignores empty masks (content
/// renders plain, probed), but usvg preprocessing drops the masked
/// subtree entirely, so the references are stripped before parsing.
pub(crate) fn strip_empty_mask_refs(xml: &[u8]) -> Cow<'_, [u8]> {
    let empty = empty_mask_ids(xml);
    if empty.is_empty() {
        return Cow::Borrowed(xml);
    }
    let lower = xml.to_ascii_lowercase();
    let mut out: Vec<u8> = Vec::with_capacity(xml.len());
    let mut i = 0;
    let mut changed = false;
    while i < xml.len() {
        let lt = match lower[i..].iter().position(|&b| b == b'<') {
            Some(p) => p + i,
            None => break,
        };
        out.extend_from_slice(&xml[i..lt]);
        if lower[lt..].starts_with(b"<!--") {
            let end = lower[lt..]
                .windows(3)
                .position(|w| w == b"-->")
                .map_or(xml.len(), |p| p + lt + 3);
            out.extend_from_slice(&xml[lt..end]);
            i = end;
            continue;
        }
        if matches!(lower.get(lt + 1), Some(b'/' | b'!' | b'?')) {
            out.push(b'<');
            i = lt + 1;
            continue;
        }
        let gt = lower[lt..]
            .iter()
            .position(|&b| b == b'>')
            .map_or(xml.len(), |p| p + lt + 1);
        let tag = &xml[lt..gt];
        match rebuild_tag(tag, &lower[lt..gt], &empty) {
            Some(rebuilt) => {
                changed = true;
                out.extend_from_slice(&rebuilt);
            }
            None => out.extend_from_slice(tag),
        }
        i = gt;
    }
    out.extend_from_slice(&xml[i..]);
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(xml)
    }
}

/// Rebuild one tag span with empty-mask references removed
/// (`mask` attribute dropped, `style` mask property → `mask:none`).
/// `None` when the tag carries no empty-mask reference.
fn rebuild_tag(tag: &[u8], tag_lower: &[u8], empty: &[String]) -> Option<Vec<u8>> {
    let mut spans: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    if let Some((s, e)) = attr_span(tag_lower, b"mask")
        && let Some(value) = attr_value(tag, tag_lower, b"mask")
        && let Some(id) = url_fragment(value)
        && empty.contains(&id)
    {
        spans.push((s, e, Vec::new()));
    }
    if let Some(style) = attr_value(tag, tag_lower, b"style")
        && let Some(span) = style_mask_span(tag_lower, style, empty)
    {
        spans.push(span);
    }
    if spans.is_empty() {
        return None;
    }
    spans.sort_by_key(|&(s, _, _)| s);
    let mut out = Vec::with_capacity(tag.len());
    let mut cur = 0;
    for (s, e, replacement) in spans {
        if s < cur {
            continue;
        }
        out.extend_from_slice(&tag[cur..s]);
        out.extend_from_slice(&replacement);
        cur = e;
    }
    out.extend_from_slice(&tag[cur..]);
    Some(out)
}

/// Span (tag-relative) of an empty-mask `style` property segment.
fn style_mask_span(
    tag_lower: &[u8],
    style: &[u8],
    empty: &[String],
) -> Option<(usize, usize, Vec<u8>)> {
    let style_lower = style.to_ascii_lowercase();
    let value_at = style_value_span(tag_lower)?;
    let mut from = 0;
    while let Some(hit) = style_lower[from..]
        .windows(4)
        .position(|w| w == b"mask")
        .map(|p| p + from)
    {
        let after = hit + 4;
        let mut j = after;
        while j < style_lower.len() && matches!(style_lower[j], b' ' | b'\t') {
            j += 1;
        }
        if j < style_lower.len() && style_lower[j] == b':' {
            let seg_end = style_lower[j..]
                .iter()
                .position(|&b| b == b';')
                .map_or(style.len(), |p| p + j);
            if let Some(id) = url_fragment(&style[j + 1..seg_end])
                && empty.contains(&id)
            {
                return Some((value_at + hit, value_at + seg_end, b"mask:none".to_vec()));
            }
        }
        from = after;
    }
    None
}

/// Pre-emission transcode failures mirroring Java bridge/renderer
/// errors, in Java's order (tree-build reference resolution before
/// paint-time rendering): unresolved paint/clip/mask/filter
/// `url(#id)` references first (Batik `Cannot find the referenced
/// element`, probed for fill and filter this lane), then WebP
/// images (bridge image load, `imgDocument is null`), then rendered
/// masks (`Invalid image layout`), then the fe* filter loud gate
/// ([`FILTER_RASTER_UNSUPPORTED`]).
pub(crate) fn check_transcode_refs(xml: &[u8], tree: &Tree) -> Result<(), String> {
    let ids = defined_ids(xml);
    for (_, id, tag, _) in svg_refs(xml) {
        if !ids.contains(&id) {
            return Err(format!(
                "Cannot find the referenced element: \"#{id}\" specified on the element <{tag}> - may be a problem of 'id'"
            ));
        }
    }
    if tree_has_webp_image(tree.root()) {
        return Err(IMG_DOCUMENT_NULL.to_string());
    }
    if tree_has_rendered_mask(tree.root()) {
        return Err("Invalid image layout".to_string());
    }
    if tree_has_filter(tree.root()) {
        return Err(FILTER_RASTER_UNSUPPORTED.to_string());
    }
    Ok(())
}
