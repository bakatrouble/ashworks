//! Shared char scanner for the text-scanned AS3 warnings
//! (`cli/text_warnings`): words, strings, comments, `[...]` metadata.

pub(crate) struct Scanner {
    pub(crate) chars: Vec<char>,
    pub(crate) pos: usize,
    pub(crate) line: u32,
    pub(crate) col: u32,
}

impl Scanner {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    pub(crate) fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    pub(crate) fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    /// Skip whitespace and `//` / `/* */` comments.
    pub(crate) fn skip_ws_comments(&mut self) {
        loop {
            match (self.peek(), self.peek_at(1)) {
                (Some(c), _) if c.is_whitespace() => {
                    self.bump();
                }
                (Some('/'), Some('/')) => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                (Some('/'), Some('*')) => {
                    self.bump();
                    self.bump();
                    while !(self.peek() == Some('*') && self.peek_at(1) == Some('/'))
                        && self.peek().is_some()
                    {
                        self.bump();
                    }
                    self.bump();
                    self.bump();
                }
                _ => return,
            }
        }
    }

    /// Skip one string literal at the cursor (`"double"` / `'single'`).
    pub(crate) fn skip_string(&mut self) {
        let Some(quote @ ('"' | '\'')) = self.peek() else {
            return;
        };
        self.bump();
        while let Some(c) = self.peek() {
            self.bump();
            if c == '\\' {
                self.bump();
            } else if c == quote || c == '\n' {
                return;
            }
        }
    }

    /// Read `[A-Za-z_$][A-Za-z0-9_$]*` at the cursor (no ws skip).
    pub(crate) fn read_word(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
                out.push(c);
                self.bump();
            } else {
                break;
            }
        }
        out
    }
}

/// One parsed `[...]` metadata block.
pub(crate) struct Meta {
    pub(crate) name: String,
    pub(crate) args: String,
}

impl Meta {
    pub(crate) fn arg_value(&self, key: &str) -> Option<String> {
        // `key="value"` (either quote) inside the args text.
        let bytes: Vec<char> = self.args.chars().collect();
        let needle: Vec<char> = key.chars().collect();
        let mut i = 0;
        while i + needle.len() + 1 < bytes.len() {
            if bytes[i..i + needle.len()] == needle[..] {
                let mut j = i + needle.len();
                while j < bytes.len() && bytes[j].is_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == '=' {
                    j += 1;
                    while j < bytes.len() && bytes[j].is_whitespace() {
                        j += 1;
                    }
                    if j < bytes.len() && (bytes[j] == '"' || bytes[j] == '\'') {
                        let quote = bytes[j];
                        let start = j + 1;
                        let mut end = start;
                        while end < bytes.len() && bytes[end] != quote {
                            end += 1;
                        }
                        return Some(bytes[start..end].iter().collect());
                    }
                }
            }
            i += 1;
        }
        None
    }

    pub(crate) fn keyless(&self) -> Option<String> {
        let trimmed = self.args.trim();
        let q = trimmed.chars().next()?;
        if q != '"' && q != '\'' {
            return None;
        }
        let inner = &trimmed[q.len_utf8()..];
        inner.find(q).map(|end| inner[..end].to_string())
    }

    pub(crate) fn has_event(&self) -> bool {
        self.arg_value("event").is_some() || self.keyless().is_some()
    }
}

/// Parse `[...]` at the cursor (cursor on `[`); `None` when malformed.
pub(crate) fn read_metadata(sc: &mut Scanner) -> Option<Meta> {
    sc.bump(); // '['
    sc.skip_ws_comments();
    let name = sc.read_word();
    if name.is_empty() {
        return None;
    }
    let mut args = String::new();
    let mut depth = 0i32;
    loop {
        match sc.peek()? {
            ']' if depth == 0 => {
                sc.bump();
                return Some(Meta { name, args });
            }
            '"' | '\'' => {
                let start_line = sc.line;
                let _ = start_line;
                let mut lit = String::new();
                let quote = sc.peek()?;
                lit.push(sc.bump()?);
                while let Some(c) = sc.peek() {
                    lit.push(sc.bump()?);
                    if c == '\\' {
                        if let Some(n) = sc.bump() {
                            lit.push(n);
                        }
                    } else if c == quote {
                        break;
                    }
                }
                args.push_str(&lit);
            }
            '(' | '[' | '{' => {
                depth += 1;
                args.push(sc.bump()?);
            }
            ')' | '}' => {
                depth -= 1;
                args.push(sc.bump()?);
            }
            c => {
                args.push(c);
                sc.bump();
            }
        }
    }
}

const ATTRS: &[&str] = &[
    "public",
    "private",
    "protected",
    "static",
    "final",
    "dynamic",
    "internal",
    "override",
    "native",
];

/// Declaration following a metadata block: `(kind, name, name_line,
/// name_col, getter, setter)`. Returns `None` when the next words
/// do not form a class/var/const/function declaration.
pub(crate) fn following_decl(sc: &mut Scanner) -> Option<(String, String, u32, u32, bool, bool)> {
    let (mut getter, mut setter) = (false, false);
    loop {
        sc.skip_ws_comments();
        let word = sc.read_word();
        if ATTRS.contains(&word.as_str()) {
            continue;
        }
        if word == "get" {
            getter = true;
            continue;
        }
        if word == "set" {
            setter = true;
            continue;
        }
        if ["class", "var", "const", "function"].contains(&word.as_str()) {
            sc.skip_ws_comments();
            let (line, col) = (sc.line, sc.col);
            let name = sc.read_word();
            if name.is_empty() {
                return None;
            }
            return Some((word, name, line, col, getter, setter));
        }
        return None;
    }
}

pub(crate) fn excerpt_line<'a>(lines: &[&'a str], line: u32) -> &'a str {
    lines
        .get(line.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("")
}
