//! FXG text-tree parsing for `super::text` (quick-xml scanner
//! producing the owned `TextTree` the wrapper generator walks).

use super::text::{TextChild, TextTree};

fn local_name(raw: &str) -> &str {
    raw.rsplit(':').next().unwrap_or(raw)
}

pub(crate) fn parse_text_tree(bytes: &[u8]) -> Result<TextTree, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    let text = std::str::from_utf8(bytes).map_err(|e| format!("fxg must be UTF-8: {e}"))?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut stack: Vec<TextTree> = Vec::new();
    let mut root: Option<TextTree> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                stack.push(TextTree {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                let node = TextTree {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                };
                push_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::End(_)) => {
                let node = stack.pop().ok_or_else(|| "unbalanced FXG".to_string())?;
                push_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::Text(e)) => {
                let decoded = quick_xml::escape::unescape(e.as_ref())
                    .map_err(|err| format!("fxg text escape: {err}"))?
                    .into_owned();
                push_text(&mut stack, decoded);
            }
            Ok(Event::CData(e)) => {
                push_text(&mut stack, e.as_ref().to_string());
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("fxg xml: {e}")),
        }
        buf.clear();
    }
    if !stack.is_empty() {
        return Err("unclosed FXG elements".to_string());
    }
    root.ok_or_else(|| "empty FXG document".to_string())
}

fn push_node(
    stack: &mut [TextTree],
    root: &mut Option<TextTree>,
    node: TextTree,
) -> Result<(), String> {
    if let Some(top) = stack.last_mut() {
        top.children.push(TextChild::Elem(node));
        Ok(())
    } else if root.is_none() {
        *root = Some(node);
        Ok(())
    } else {
        Err("multiple FXG roots".to_string())
    }
}

fn push_text(stack: &mut [TextTree], text: String) {
    // No merging: each parser text event becomes its own child,
    // mirroring Java's per-`characters()` CDATA nodes
    // (`FXGSAXScanner.java:333-340`).
    if let Some(top) = stack.last_mut() {
        top.children.push(TextChild::Text(text));
    }
}

fn element_attrs(e: &quick_xml::events::BytesStart<'_>) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| format!("fxg attr: {e}"))?;
        let key = local_name(a.key.as_ref()).to_string();
        if key == "xmlns" || key.starts_with("xmlns:") {
            continue;
        }
        let raw = a.value.into_owned();
        let value = quick_xml::escape::unescape(&raw)
            .map_err(|e| format!("fxg attr escape: {e}"))?
            .into_owned();
        out.push((key, value));
    }
    Ok(out)
}
