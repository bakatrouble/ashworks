//! E4X markup printing.
//!
//! `XmlPart::Text` is entity-decoded markup (tags, attribute
//! quotes, and text content merged), so printing re-encodes the
//! characters that are structural or would re-decode differently:
//! `&` always, `{`/`}` always (embeds are separate parts), a
//! backslash that begins a `\uXXXX` escape, `"`/`'` inside a
//! quoted attribute value, and a `<` that does not open a tag.
//! `XmlPart::Raw` (CDATA, comments, PIs) is emitted verbatim.
//!
//! Two scanner losses are repaired structurally: a bare
//! attribute embed (`name={e}`) arrives split as text ending in a
//! synthetic `="` / starting with a synthetic `"`, which the
//! printer undoes; and close tags the scanner dropped (`</>`
//! empty closes, computed `</{e}>` names) leave the element depth
//! positive at the end, where the printer appends `</>` per open
//! level — empty closes are not recorded in the text, so the
//! reparse lands on the same parts. A computed open tag
//! (`<{e}>…`) arrives as a leading expression part and regains
//! its `<`. Computed names in nested position lost their `<`/`</`
//! in the scanner and cannot be told from content embeds; those
//! print as content embeds (see the crate docs).

use ash_asc_parser::ast::{Expr, XmlPart};
use ash_doc_ir::Doc;

use super::Printer;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Content,
    Tag,
    Quote(char),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TagKind {
    Open,
    Close,
}

struct XmlEmit {
    out: String,
    state: State,
    tag_kind: TagKind,
    depth: i32,
    prev_char: Option<char>,
    char_before_quote: Option<char>,
    quote_value_chars: usize,
    expect_close_quote: bool,
}

impl XmlEmit {
    fn new() -> Self {
        Self {
            out: String::new(),
            state: State::Content,
            tag_kind: TagKind::Open,
            depth: 0,
            prev_char: None,
            char_before_quote: None,
            quote_value_chars: 0,
            expect_close_quote: false,
        }
    }

    fn emit(&mut self, text: &str) {
        self.out.push_str(text);
        if let Some(last) = text.chars().last() {
            self.prev_char = Some(last);
        }
    }

    fn emit_char(&mut self, ch: char) {
        self.out.push(ch);
        self.prev_char = Some(ch);
    }
}

impl Printer<'_> {
    pub(crate) fn xml_doc(&self, parts: &[XmlPart], is_list: bool) -> Doc {
        if let [XmlPart::Raw(raw)] = parts {
            return Doc::text(raw.clone());
        }
        let mut emit = XmlEmit::new();
        if is_list {
            emit.emit("<>");
            emit.depth = 1;
        } else if matches!(parts.first(), Some(XmlPart::Expr(_))) {
            // Computed open tag: the scanner dropped the `<`.
            emit.emit("<");
            emit.state = State::Tag;
            emit.tag_kind = TagKind::Open;
        }
        for (index, part) in parts.iter().enumerate() {
            match part {
                XmlPart::Text(text) => Self::xml_text(&mut emit, text),
                XmlPart::Raw(raw) => {
                    emit.expect_close_quote = false;
                    emit.emit(raw);
                }
                XmlPart::Expr(expr) => {
                    let _ = index;
                    self.xml_embed(&mut emit, expr);
                }
            }
        }
        if let State::Quote(quote) = emit.state {
            emit.emit_char(quote);
            emit.state = State::Tag;
        }
        while emit.depth > 0 {
            emit.out.push_str("</>");
            emit.depth -= 1;
        }
        Doc::text(emit.out)
    }

    fn xml_embed(&self, emit: &mut XmlEmit, expr: &Expr) {
        // Bare attribute embed split by the scanner: text ends in
        // a synthetic `="` and the next text starts with `"`.
        if emit.state == State::Quote('"')
            && emit.quote_value_chars == 0
            && emit.char_before_quote == Some('=')
            && emit.out.ends_with('"')
        {
            emit.out.pop();
            emit.prev_char = Some('=');
            emit.expect_close_quote = true;
            emit.state = State::Tag;
        }
        let rendered = ash_doc_ir::render(&self.expr_doc(expr), &self.options.render_options());
        emit.emit(&format!("{{{rendered}}}"));
    }

    fn xml_text(emit: &mut XmlEmit, text: &str) {
        let mut chars: Vec<char> = text.chars().collect();
        if emit.expect_close_quote {
            emit.expect_close_quote = false;
            if chars.first() == Some(&'"') {
                chars.remove(0);
                emit.state = State::Tag;
            }
        }
        let mut index = 0usize;
        while index < chars.len() {
            let ch = chars[index];
            index += 1;
            if at_unicode_escape(&chars, index - 1) {
                emit.emit("\\u005c");
                continue;
            }
            match emit.state {
                State::Quote(quote) => {
                    if ch == quote {
                        emit.emit_char(ch);
                        emit.state = State::Tag;
                    } else {
                        emit.quote_value_chars += 1;
                        emit_quoted_char(emit, ch);
                    }
                }
                State::Tag => match ch {
                    '>' => {
                        let self_closed = emit.prev_char == Some('/');
                        emit.emit_char(ch);
                        match emit.tag_kind {
                            TagKind::Open => {
                                if !self_closed {
                                    emit.depth += 1;
                                }
                            }
                            TagKind::Close => emit.depth -= 1,
                        }
                        emit.state = State::Content;
                    }
                    '"' | '\'' => {
                        emit.char_before_quote = emit.prev_char;
                        emit.quote_value_chars = 0;
                        emit.emit_char(ch);
                        emit.state = State::Quote(ch);
                    }
                    '&' => emit.emit("&amp;"),
                    '{' => emit.emit("&#123;"),
                    '}' => emit.emit("&#125;"),
                    '<' => emit.emit("&lt;"),
                    _ => emit.emit_char(ch),
                },
                State::Content => match ch {
                    '<' => {
                        let next = chars.get(index).copied();
                        if next == Some('/') {
                            emit.tag_kind = TagKind::Close;
                            emit.emit_char(ch);
                            emit.state = State::Tag;
                        } else if next.is_some_and(is_xml_name_start) {
                            emit.tag_kind = TagKind::Open;
                            emit.emit_char(ch);
                            emit.state = State::Tag;
                        } else {
                            emit.emit("&lt;");
                        }
                    }
                    '&' => emit.emit("&amp;"),
                    '{' => emit.emit("&#123;"),
                    '}' => emit.emit("&#125;"),
                    _ => emit.emit_char(ch),
                },
            }
        }
    }
}

fn emit_quoted_char(emit: &mut XmlEmit, ch: char) {
    match ch {
        '&' => emit.emit("&amp;"),
        '{' => emit.emit("&#123;"),
        '}' => emit.emit("&#125;"),
        '"' => emit.emit("&quot;"),
        '\'' => emit.emit("&apos;"),
        _ => emit.emit_char(ch),
    }
}

fn is_xml_name_start(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == ':'
}

fn at_unicode_escape(chars: &[char], index: usize) -> bool {
    chars.get(index) == Some(&'\\')
        && chars.get(index + 1) == Some(&'u')
        && chars
            .get(index + 2..index + 6)
            .is_some_and(|hex| hex.iter().all(|&c| c.is_ascii_hexdigit()))
}
