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
use super::watchers_extra::{encode_seg, suppressed_segment};
use super::xml_pred::{PredSide, pred_side_kind, split_pred_sides};

/// One token after the XML root. Child/attribute names may be
/// namespace-qualified (`ns::item`, `QualifiedIdentifierNode`
/// `:733-752,1367-1378`); predicate tokens carry their top-level
/// binary-operator sides as written.
#[derive(Debug, Clone)]
pub(super) enum XmlTok {
    Child(String),
    Attr(String),
    Pred(Vec<String>),
    Index(String),
    /// `.name(args)` invoke (`InvokeNode` `:579-597`): the
    /// `FunctionReturnWatcher` consumes an id but never writes
    /// on an XML receiver (no bindable events).
    Invoke(Vec<String>),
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
    let s = s.strip_prefix("this.").unwrap_or(s);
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
                toks.push(XmlTok::Pred(split_pred_sides(content)?));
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

/// `ident` or `ns::ident` (a qualified selector name,
/// `QualifiedIdentifierNode` `:733-752`).
pub(super) fn parse_qname_at(s: &str, pos: usize) -> Option<(String, usize)> {
    let (first, next) = parse_ident_at(s, pos)?;
    if let Some(rest) = s[next..].strip_prefix("::") {
        let (second, end) = parse_ident_at(s, next + 2)?;
        let _ = rest;
        return Some((format!("{first}::{second}"), end));
    }
    Some((first, next))
}

fn parse_child_or_attr(s: &str, pos: usize) -> Option<(XmlTok, usize)> {
    if s[pos..].starts_with('@') {
        let (name, next) = parse_qname_at(s, pos + 1)?;
        Some((XmlTok::Attr(name), next))
    } else {
        let (name, next) = parse_qname_at(s, pos)?;
        if s[next..].starts_with('(') {
            let close = find_matching_close(s, next, '(', ')')?;
            let inner = s[next + 1..close].trim();
            let args = if inner.is_empty() {
                Vec::new()
            } else {
                super::compound::split_top_level(inner, ',')?
            };
            return Some((XmlTok::Invoke(args), close + 1));
        }
        Some((XmlTok::Child(name), next))
    }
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
        self.is_xml_root(&root)
    }

    /// Written chain + extra root chains for an XML source (see the
    /// module doc). `None` outside the E4X slice.
    /// Whether `name` roots an XML path: an `fx:XML`/`fx:XMLList`
    /// declaration, or a document member/script var typed
    /// `XML`/`XMLList` (Java marks the expression XML-typed from the
    /// member ref type, `:702-708`).
    pub(super) fn is_xml_root(&self, name: &str) -> bool {
        if self.xml_roots.contains(name) {
            return true;
        }
        let ty = self
            .script_var_decl(name)
            .and_then(|decl| decl.ty)
            .or_else(|| self.members.get(name).map(|member| member.ty.clone()));
        matches!(ty.as_deref(), Some(t) if matches!(t.rsplit('.').next(), Some("XML" | "XMLList")))
    }

    /// Encoded XML root segment: a suppressed root (a script XML
    /// var without events) writes itself with its found events
    /// (none — `@-`) when a written `XMLWatcher` child hangs under
    /// it (`PropertyWatcher.shouldWriteSelf` effective-written
    /// rule, `PropertyWatcher.java:39-62`; the XML child never
    /// suppresses, `findEvents` `:1018-1043`). Bare suppressed
    /// roots stay silent markers.
    pub(super) fn xml_root_seg(&self, root: &str, has_written_child: bool) -> String {
        match self.root_seg_info(root) {
            Some(info) if !info.suppressed || has_written_child => encode_seg(root, &info, true),
            Some(_) => suppressed_segment(root),
            None => {
                if has_written_child {
                    format!("{root}@-")
                } else {
                    suppressed_segment(root)
                }
            }
        }
    }

    pub(super) fn xml_parts(&self, source: &str) -> Option<(Vec<String>, Vec<Vec<String>>)> {
        let (root, toks) = parse_xml_path(source)?;
        if !self.is_xml_root(&root) {
            return None;
        }
        let has_child = toks
            .iter()
            .any(|t| matches!(t, XmlTok::Child(_) | XmlTok::Attr(_)));
        let mut chain = vec![self.xml_root_seg(&root, has_child)];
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
                XmlTok::Pred(sides) => {
                    for side in sides {
                        match pred_side_kind(side)? {
                            PredSide::Attr(name) => {
                                extras.push(vec![suppressed_segment(&name)]);
                            }
                            PredSide::Literal => {}
                            PredSide::Expr(text) => {
                                extras.extend(self.pred_expr_chains(&text)?);
                            }
                        }
                    }
                }
                XmlTok::Invoke(args) => {
                    for arg in args {
                        extras.extend(self.source_chains(arg)?);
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
        if !self.is_xml_root(&root) {
            return None;
        }
        let root_id = sim.root(&root);
        let has_child = toks
            .iter()
            .any(|t| matches!(t, XmlTok::Child(_) | XmlTok::Attr(_)));
        let mut annotated = vec![format!("{}:{root_id}", self.xml_root_seg(&root, has_child))];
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
                XmlTok::Pred(sides) => {
                    for side in sides {
                        self.sim_pred_side(sim, &mut extras, bid, side)?;
                    }
                }
                XmlTok::Invoke(args) => {
                    // Unwritten `FunctionReturnWatcher` consumes
                    // one id; arguments walk as fresh roots.
                    sim.fresh();
                    for arg in args {
                        self.sim_source(sim, &mut extras, bid, arg)?;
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
                            let seg = super::repeater::repcomp_root_seg(
                                sim,
                                &ident,
                                self.root_seg_encode(&ident),
                            );
                            extras.push((bid, vec![format!("{seg}:{rid}")]));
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
