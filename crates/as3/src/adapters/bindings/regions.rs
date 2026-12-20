//! Inline `<fx:Component>` body regions for binding validation.

use super::scrape::{find_close_tag, tag_end};

/// One inline `<fx:Component>` / `<mx:Component>` body region in the
/// masked document text (offsets preserved by blanking).
#[derive(Debug, Clone)]
pub(crate) struct InlineRegion {
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// The inline root element local name ends with `ItemRenderer`.
    pub(crate) is_item_renderer: bool,
    /// The inline root element's qualified name as written
    /// (`s:DataRenderer`), when the body starts with an element:
    /// the generated inner class extends that element's class, so
    /// its inherited members scope the region's bindings.
    pub(crate) root_element: Option<String>,
}

/// Byte ranges of inline `<fx:Component>` / `<mx:Component>` bodies.
/// Every inline body becomes its own unit in the reference
/// (`InterfaceCompiler.java:1272-1274`, `1418-1473`), whatever its root;
/// the `is_item_renderer` flag (root local name ends with
/// `ItemRenderer`) additionally drives the inherited-`data` scope rule.
pub(crate) fn inline_component_regions(masked: &str) -> Vec<InlineRegion> {
    let mut regions = Vec::new();
    for prefix in ["fx", "mx"] {
        let open = format!("<{prefix}:Component");
        let close = format!("</{prefix}:Component");
        let mut search = 0usize;
        while let Some(rel) = masked[search..].find(&open) {
            let start = search + rel;
            let Some(tag_stop) = tag_end(masked, start) else {
                break;
            };
            // Root element local name: first tag after the open tag.
            let mut i = tag_stop;
            while i < masked.len() && masked.as_bytes()[i].is_ascii_whitespace() {
                i += 1;
            }
            let mut is_renderer = false;
            let mut root_element = None;
            if masked[i..].starts_with('<') {
                let name_start = i + 1;
                let mut j = name_start;
                while j < masked.len()
                    && (masked.as_bytes()[j].is_ascii_alphanumeric()
                        || matches!(masked.as_bytes()[j], b'_' | b'-' | b'.' | b':'))
                {
                    j += 1;
                }
                let name = &masked[name_start..j];
                let local = name.rsplit(':').next().unwrap_or(name);
                is_renderer = local.ends_with("ItemRenderer");
                root_element = (!name.is_empty()).then(|| name.to_string());
            }
            // Matching close (nested inline components counted).
            let mut depth = 1i32;
            let mut scan = tag_stop;
            let mut end = masked.len();
            while scan < masked.len() {
                if masked[scan..].starts_with(&close) {
                    depth -= 1;
                    if depth == 0 {
                        end = masked[scan..]
                            .find('>')
                            .map_or(masked.len(), |at| scan + at + 1);
                        break;
                    }
                    scan += close.len();
                } else if masked[scan..].starts_with(&open) {
                    depth += 1;
                    scan += open.len();
                } else {
                    scan += 1;
                }
            }
            regions.push(InlineRegion {
                start,
                end,
                is_item_renderer: is_renderer,
                root_element,
            });
            search = tag_stop;
        }
    }
    regions
}

/// Whether any `<fx:Metadata>` / `<mx:Metadata>` body in `text`
/// declares `[HostComponent(…)]`: the generated class then carries
/// the metadata and `HostComponentExtension.parse2` injects the
/// `hostComponent` var into its scope (`HostComponentExtension.java`
/// via the `flex-as3` host-component pass), so binding roots named
/// `hostComponent` resolve exactly like script-declared members.
/// Bodies end at the matching close tag (the `script_bodies` rule),
/// so a `[HostComponent(` in Script text or comments never counts.
pub(crate) fn metadata_declares_host_component(text: &str) -> bool {
    for prefix in ["fx", "mx"] {
        let open = format!("<{prefix}:Metadata");
        let close = format!("</{prefix}:Metadata");
        let mut i = 0usize;
        while let Some(rel) = text[i..].find(&open) {
            let start = i + rel;
            let Some(tag_stop) = tag_end(text, start) else {
                break;
            };
            if text[start..tag_stop].ends_with("/>") {
                i = tag_stop;
                continue;
            }
            let Some(close_rel) = find_close_tag(&text[tag_stop..], &close) else {
                break;
            };
            if text[tag_stop..tag_stop + close_rel].contains("[HostComponent(") {
                return true;
            }
            i = tag_stop + close_rel;
        }
    }
    false
}
