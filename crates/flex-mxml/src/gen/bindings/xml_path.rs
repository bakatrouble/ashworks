//! XML (E4X) binding-source paths (`DataBindingFirstPassEvaluator`
//! `insideXMLExpression` handling, `:579-649,651-726,1380-1490`):
//! descendant (`..`) access, `@attribute` selectors, filter
//! predicates (`item.(…)`, parsed as with/invoke expressions), and
//! `[index]` suffixes. The written tree is the root
//! `PropertyWatcher` plus at most one `XMLWatcher` (the first
//! child/attribute token; deeper `XMLWatcher`s never write because
//! `XMLWatcher.shouldWriteSelf` is false under an `XMLWatcher`
//! parent, `XMLWatcher.java:33-36`); every other token still
//! consumes a watcher id in creation order.

use super::super::Codegen;
use super::sim::Sim;
use super::watchers_extra::suppressed_segment;

/// One token after the XML root.
#[derive(Debug, Clone)]
pub(super) enum XmlTok {
    Child(String),
    Attr(String),
    Pred(Vec<PredIdent>),
    Index(String),
}

/// One identifier inside a filter predicate.
#[derive(Debug, Clone)]
pub(super) struct PredIdent {
    pub(super) name: String,
    pub(super) attr: bool,
    pub(super) dotted: bool,
}

/// Byte index of the `close` matching the `open` at byte `start`
/// (string-aware).
pub(super) fn find_matching_close(s: &str, start: usize, open: char, close: char) -> Option<usize> {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let start_ci = chars.iter().position(|(b, _)| *b == start)?;
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    let mut i = start_ci;
    while i < chars.len() {
        let (byte_pos, c) = chars[i];
        if let Some(q) = in_str {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        match c {
            '"' | '\'' => in_str = Some(c),
            c if c == open => depth += 1,
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(byte_pos);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Parse an XML-rooted source into `(root, tokens)`.
pub(super) fn parse_xml_path(source: &str) -> Option<(String, Vec<XmlTok>)> {
    let s = source.trim();
    let (root, mut pos) = parse_ident_at(s, 0)?;
    let mut toks = Vec::new();
    while pos < s.len() {
        let rest = &s[pos..];
        if let Some(after) = rest.strip_prefix("..") {
            pos += 2;
            let (tok, next) = parse_child_or_attr(s, pos)?;
            pos = next;
            let _ = after;
            toks.push(tok);
        } else if let Some(after) = rest.strip_prefix('.') {
            pos += 1;
            if s[pos..].starts_with('(') {
                let close = find_matching_close(s, pos, '(', ')')?;
                let content = &s[pos + 1..close];
                toks.push(XmlTok::Pred(pred_idents(content)?));
                pos = close + 1;
            } else {
                let (tok, next) = parse_child_or_attr(s, pos)?;
                pos = next;
                toks.push(tok);
            }
            let _ = after;
        } else if rest.starts_with('[') {
            let close = find_matching_close(s, pos, '[', ']')?;
            toks.push(XmlTok::Index(s[pos + 1..close].trim().to_string()));
            pos = close + 1;
        } else {
            return None;
        }
    }
    Some((root, toks))
}

fn parse_ident_at(s: &str, pos: usize) -> Option<(String, usize)> {
    let mut end = pos;
    for (i, c) in s[pos..].char_indices() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            end = pos + i + c.len_utf8();
        } else {
            break;
        }
    }
    if end == pos {
        return None;
    }
    let ident = &s[pos..end];
    if !super::super::scope::is_valid_identifier(ident) {
        return None;
    }
    Some((ident.to_string(), end))
}

fn parse_child_or_attr(s: &str, pos: usize) -> Option<(XmlTok, usize)> {
    if s[pos..].starts_with('@') {
        let (name, next) = parse_ident_at(s, pos + 1)?;
        Some((XmlTok::Attr(name), next))
    } else {
        let (name, next) = parse_ident_at(s, pos)?;
        Some((XmlTok::Child(name), next))
    }
}

/// Identifiers of a filter predicate in order (strings skipped).
/// A call inside the predicate falls outside the slice (`None`).
fn pred_idents(content: &str) -> Option<Vec<PredIdent>> {
    let chars: Vec<char> = content.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' || c == '\'' {
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' {
                    i += 2;
                    continue;
                }
                let done = chars[i] == c;
                i += 1;
                if done {
                    break;
                }
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            if !super::super::scope::is_valid_identifier(&name) {
                return None;
            }
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && chars[j] == '(' {
                return None;
            }
            let mut prev: Option<char> = None;
            let mut k = start;
            while k > 0 {
                k -= 1;
                if !chars[k].is_whitespace() {
                    prev = Some(chars[k]);
                    break;
                }
            }
            out.push(PredIdent {
                name,
                attr: prev == Some('@'),
                dotted: prev == Some('.'),
            });
            continue;
        }
        i += 1;
    }
    if out.is_empty() {
        return None;
    }
    Some(out)
}

/// Distinct bare identifiers of an index expression (no dots/calls
/// admitted by the caller).
pub(super) fn bare_index_idents(expr: &str) -> Vec<String> {
    let chars: Vec<char> = expr.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_alphabetic() || chars[i] == '_' || chars[i] == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            if !out.contains(&ident) {
                out.push(ident);
            }
        } else {
            i += 1;
        }
    }
    out
}

impl Codegen<'_> {
    /// Whether `source` parses as an XML-rooted path.
    pub(super) fn is_xml_source(&self, source: &str) -> bool {
        let Some((root, _)) = parse_xml_path(source) else {
            return false;
        };
        self.xml_roots.contains(&root)
    }

    /// Written chain + extra root chains for an XML source (see the
    /// module doc). `None` outside the E4X slice.
    pub(super) fn xml_parts(&self, source: &str) -> Option<(Vec<String>, Vec<Vec<String>>)> {
        let (root, toks) = parse_xml_path(source)?;
        if !self.xml_roots.contains(&root) {
            return None;
        }
        let mut chain = vec![format!("{root}@{}", self.root_ev(&root))];
        let mut extras: Vec<Vec<String>> = Vec::new();
        let mut first_seen = false;
        for tok in &toks {
            match tok {
                XmlTok::Child(name) | XmlTok::Attr(name) => {
                    if !first_seen {
                        chain.push(format!("{name}@xml"));
                        first_seen = true;
                    }
                }
                XmlTok::Pred(idents) => {
                    for (i, id) in idents.iter().enumerate() {
                        let seg = if i > 0 && !id.attr && !id.dotted {
                            self.root_seg_encode(&id.name)
                        } else {
                            suppressed_segment(&id.name)
                        };
                        extras.push(vec![seg]);
                    }
                }
                XmlTok::Index(expr) => {
                    if super::sim::is_bare_literal(expr) {
                        continue;
                    }
                    if expr.contains('.') || expr.contains('(') {
                        return None;
                    }
                    for ident in bare_index_idents(expr) {
                        extras.push(vec![self.root_seg_encode(&ident)]);
                    }
                }
            }
        }
        Some((chain, extras))
    }

    /// Creation-order simulation for an XML source: root and first
    /// child creations dedupe by name (as ordinary roots/children);
    /// deeper tokens consume fresh ids (unwritten `XMLWatcher`s);
    /// predicate/index identifiers become roots (the binary/`with`
    /// watcher-list resets, `:279-302,609-649`).
    pub(super) fn sim_xml(
        &self,
        sim: &mut Sim,
        out: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        source: &str,
    ) -> Option<()> {
        let (root, toks) = parse_xml_path(source)?;
        if !self.xml_roots.contains(&root) {
            return None;
        }
        let root_id = sim.root(&root);
        let mut annotated = vec![format!("{}:{root_id}", self.root_seg_encode(&root))];
        let mut extras: Vec<(usize, Vec<String>)> = Vec::new();
        let mut first_seen = false;
        for tok in &toks {
            match tok {
                XmlTok::Child(name) | XmlTok::Attr(name) => {
                    if first_seen {
                        sim.fresh();
                    } else {
                        let id = sim.child(root_id, name);
                        annotated.push(format!("{name}@xml:{id}"));
                        first_seen = true;
                    }
                }
                XmlTok::Pred(idents) => {
                    for (i, id) in idents.iter().enumerate() {
                        let rid = sim.root(&id.name);
                        let seg = if i > 0 && !id.attr && !id.dotted {
                            self.root_seg_encode(&id.name)
                        } else {
                            suppressed_segment(&id.name)
                        };
                        extras.push((bid, vec![format!("{seg}:{rid}")]));
                    }
                }
                XmlTok::Index(expr) => {
                    if super::sim::is_bare_literal(expr) {
                        // Orphan AE watcher from the literal hook
                        // (`LiteralNumberNode`, `:599-607`).
                        sim.fresh();
                    } else {
                        if expr.contains('.') || expr.contains('(') {
                            return None;
                        }
                        for ident in bare_index_idents(expr) {
                            let rid = sim.root(&ident);
                            extras.push((
                                bid,
                                vec![format!("{}:{rid}", self.root_seg_encode(&ident))],
                            ));
                        }
                    }
                }
            }
        }
        out.push((bid, annotated));
        out.extend(extras);
        Some(())
    }
}
