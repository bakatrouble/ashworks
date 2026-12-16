// ---------------------------------------------------------------------------
// Tiny FXG node tree (quick-xml pull → owned tree, namespaces stripped)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct FxgNode {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) children: Vec<FxgNode>,
}

impl FxgNode {
    pub(crate) fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Local name: strip any `prefix:` (namespaces, `d:`/`afx:`/`flm:` design
/// attributes all collapse to their local part).
fn local_name(raw: &str) -> &str {
    raw.rsplit(':').next().unwrap_or(raw)
}

pub(crate) fn parse_fxg_tree(bytes: &[u8]) -> Result<FxgNode, String> {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    let text = std::str::from_utf8(bytes).map_err(|e| format!("fxg must be UTF-8: {e}"))?;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    // Stack of open elements; the finished root returns at the end.
    let mut stack: Vec<FxgNode> = Vec::new();
    let mut root: Option<FxgNode> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                stack.push(FxgNode {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                let node = FxgNode {
                    name: local_name(e.name().as_ref()).to_string(),
                    attrs: element_attrs(&e)?,
                    children: Vec::new(),
                };
                if let Some(top) = stack.last_mut() {
                    top.children.push(node);
                } else if root.is_none() {
                    root = Some(node);
                } else {
                    return Err("multiple FXG roots".to_string());
                }
            }
            Ok(Event::End(_)) => {
                let node = stack.pop().ok_or_else(|| "unbalanced FXG".to_string())?;
                if let Some(top) = stack.last_mut() {
                    top.children.push(node);
                } else if root.is_none() {
                    root = Some(node);
                } else {
                    return Err("multiple FXG roots".to_string());
                }
            }
            Ok(
                Event::Text(_)
                | Event::CData(_)
                | Event::Comment(_)
                | Event::PI(_)
                | Event::DocType(_)
                | Event::Decl(_)
                | Event::GeneralRef(_),
            ) => {}
            Err(e) => return Err(format!("fxg xml: {e}")),
            Ok(Event::Eof) => break,
        }
        buf.clear();
    }
    if !stack.is_empty() {
        return Err("unclosed FXG elements".to_string());
    }
    root.ok_or_else(|| "empty FXG document".to_string())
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
