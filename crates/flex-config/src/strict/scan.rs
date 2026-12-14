//! Minimal well-formed XML tree (line-aware, comment/PI/prolog tolerant).

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) name: String,
    /// Without-namespace attributes, source order. The
    /// `FileConfigurator.Handler` reads `append`/`file-path` via
    /// `attributes.getValue("", …)` (`FileConfigurator.java:258,278`).
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) children: Vec<Child>,
    pub(crate) line: u32,
}

#[derive(Debug)]
pub(crate) enum Child {
    Elem(Node),
    Text(String),
}

pub(crate) fn line_of(text: &str, offset: usize) -> u32 {
    let clamped = offset.min(text.len());
    let count = text[..clamped].matches('\n').count();
    u32::try_from(count + 1).unwrap_or(u32::MAX)
}

/// Incremental tree builder over the raw text.
struct Builder<'a> {
    text: &'a str,
    stack: Vec<Node>,
    root: Option<Node>,
    text_buf: String,
    has_text: bool,
}

impl Builder<'_> {
    fn push_text_byte(&mut self, b: u8) {
        if self.stack.is_empty() {
            return;
        }
        has_text_set(&mut self.has_text);
        self.text_buf.push(b as char);
    }

    /// Flush pending character data into the current element.
    fn flush_text(&mut self) {
        if self.text_buf.trim().is_empty() {
            self.text_buf.clear();
        }
        if has_text_take(&mut self.has_text) {
            if let Some(top) = self.stack.last_mut() {
                if self.text_buf.trim().is_empty() {
                    self.text_buf.clear();
                } else {
                    top.children
                        .push(Child::Text(std::mem::take(&mut self.text_buf)));
                }
            } else {
                self.text_buf.clear();
            }
        }
    }

    /// Skip `<!--…-->`, `<?…?>`, `<!…>`; returns the new offset, or `None`
    /// when the rest has no tag at all.
    fn skip_markup(rest: &str) -> Option<usize> {
        if rest.starts_with("<!--") {
            return Some(rest.find("-->")? + 3);
        }
        if rest.starts_with("<?") {
            return Some(rest.find("?>")? + 2);
        }
        if rest.starts_with("<!") {
            return Some(rest.find('>')? + 1);
        }
        None
    }

    /// Consume one `</name>` close tag at `rest` (already known to start
    /// with `</` and contain `>`); returns `false` on nesting errors.
    fn push_close(&mut self) -> bool {
        let Some(node) = self.stack.pop() else {
            return false;
        };
        if let Some(top) = self.stack.last_mut() {
            top.children.push(Child::Elem(node));
        } else if self.root.is_none() {
            self.root = Some(node);
        }
        true
    }

    /// Consume one `<name …>` / `<name …/>` open tag; `None` on malformed
    /// input. `offset` is the tag's byte offset (for line numbers).
    fn push_open(&mut self, rest: &str, offset: usize) -> Option<()> {
        let end = rest.find('>')?;
        let inner = &rest[1..end];
        let self_close = inner.trim_end().ends_with('/');
        let inner = inner.trim();
        let inner = inner.strip_suffix('/').unwrap_or(inner).trim();
        let name = inner.split_whitespace().next().unwrap_or("");
        if name.is_empty() {
            return None;
        }
        let node = Node {
            name: name.to_string(),
            attrs: parse_attrs(inner),
            children: Vec::new(),
            line: line_of(self.text, offset),
        };
        if self_close {
            if let Some(top) = self.stack.last_mut() {
                top.children.push(Child::Elem(node));
            } else if self.root.is_none() {
                self.root = Some(node);
            }
        } else {
            self.stack.push(node);
        }
        Some(())
    }
}

fn has_text_set(flag: &mut bool) {
    *flag = true;
}

fn has_text_take(flag: &mut bool) -> bool {
    std::mem::replace(flag, false)
}

/// Source-order attributes of an open tag's inner text (`<name a="b" c='d'/>`).
/// Quoted values may contain whitespace, as the SAX parser allows.
fn parse_attrs(inner: &str) -> Vec<(String, String)> {
    let bytes = inner.as_bytes();
    let mut i = 0;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut out = Vec::new();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = &inner[key_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let quote = bytes.get(i).copied();
        let value = if quote == Some(b'"') || quote == Some(b'\'') {
            let q = quote.unwrap_or(b'"');
            i += 1;
            let value_start = i;
            while i < bytes.len() && bytes[i] != q {
                i += 1;
            }
            let value = &inner[value_start..i];
            if i < bytes.len() {
                i += 1;
            }
            value
        } else {
            let value_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            &inner[value_start..i]
        };
        out.push((key.to_string(), value.to_string()));
    }
    out
}

pub(crate) fn parse_tree(text: &str) -> Option<Node> {
    let bytes = text.as_bytes();
    let mut state = Builder {
        text,
        stack: Vec::new(),
        root: None,
        text_buf: String::new(),
        has_text: false,
    };
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            state.push_text_byte(bytes[i]);
            i += 1;
            continue;
        }
        state.flush_text();
        let rest = &text[i..];
        if let Some(skip) = Builder::skip_markup(rest) {
            i += skip;
            continue;
        }
        if rest.starts_with("</") {
            if !state.push_close() {
                return None;
            }
            i += rest.find('>').unwrap_or(rest.len()) + 1;
            continue;
        }
        let end = rest.find('>')?;
        state.push_open(rest, i)?;
        i += end + 1;
    }
    if state.root.is_none()
        && let Some(node) = state.stack.pop()
        && state.stack.is_empty()
    {
        return Some(node);
    }
    state.root
}
