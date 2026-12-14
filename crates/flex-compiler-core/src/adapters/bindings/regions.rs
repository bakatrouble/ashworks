//! Inline `<fx:Component>` body regions for binding validation.

use super::scrape::tag_end;

/// One inline `<fx:Component>` / `<mx:Component>` body region in the
/// masked document text (offsets preserved by blanking).
#[derive(Debug, Clone, Copy)]
pub(crate) struct InlineRegion {
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// The inline root element local name ends with `ItemRenderer`.
    pub(crate) is_item_renderer: bool,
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
            });
            search = tag_stop;
        }
    }
    regions
}
