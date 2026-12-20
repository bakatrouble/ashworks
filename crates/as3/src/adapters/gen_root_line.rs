//! Root-tag-close line lookup for the debug-line boilerplate fallback
//! (extracted from `gen_errors.rs` for the layout cap).

/// Line (1-based) of the root opening tag's closing `>` in MXML source.
pub(super) fn root_tag_close_line(text: &str, doc: &flex_mxml::dom::Document) -> Option<u32> {
    use flex_mxml::dom::Node;
    let start_line = match &doc.root {
        Node::Application { tag, .. }
        | Node::Component { tag, .. }
        | Node::Anonymous { tag, .. } => tag.line,
        _ => return None,
    };
    let mut line = 1u32;
    let mut i = 0usize;
    let bytes = text.as_bytes();
    while i < bytes.len() && line < start_line {
        if bytes[i] == b'\n' {
            line += 1;
        }
        i += 1;
    }
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            line += 1;
        }
        if bytes[i] == b'>' {
            return Some(line);
        }
        i += 1;
    }
    Some(start_line)
}
