//! Watcher-chain specs for the companion `_WatcherSetupUtil` unit
//! (the `simple_watcher_chains` eligibility slice).

use super::member_call::parse_member_call;
use super::watchers_extra::{SegInfo, effective_flags, encode_seg};

impl super::super::Codegen<'_> {
    /// Watcher specs for the companion `_WatcherSetupUtil` unit when
    /// every binding source resolves through the covered shapes:
    /// plain dotted paths (optional trailing `[index]`), XML/E4X
    /// paths, repeater `currentItem`/`currentIndex` paths, calls
    /// (bare/member, cast and call-result primaries), and compound
    /// `+` sources. Segment resolution is Java `findEvents`
    /// (`DataBindingFirstPassEvaluator.java:873-1044`) over the
    /// component model — see `watchers_extra::seg_info`. Anything
    /// else returns `None` and keeps the skeleton util. Segments
    /// encode as `name@ev1,ev2` (`!` = non-committing, `@-` = null
    /// events, `~suppressed~{name}` = silent suppressed watcher);
    /// chains carry their binding id and are root-ordered by the
    /// emitter.
    pub(crate) fn simple_watcher_chains(&self) -> Option<Vec<(usize, Vec<String>)>> {
        if self.bindings.is_empty() {
            return None;
        }
        let mut chains: Vec<(usize, Vec<String>)> = Vec::with_capacity(self.bindings.len());
        let mut bid = 0usize;
        let mut attr_reverses: Vec<usize> = Vec::new();
        let mut legacy = super::repeater::LegacyRepcomp::default();
        for (i, b) in self.bindings.iter().enumerate() {
            let parents = self.dest_rep_parents(&b.dest);
            self.set_watch_dest_parents(parents.clone());
            let level = parents.len();
            let fwd = bid;
            for mut segs in self.source_chains(&b.source)? {
                if let Some(first) = segs.first_mut() {
                    *first = legacy.apply(self, first.clone(), level);
                }
                chains.push((fwd, segs));
            }
            bid += 1;
            match b.two_way {
                super::super::TwoWayDest::FxRootOnly => {
                    let root = b.dest.split('.').next()?;
                    if !self.members.contains_key(root) && !self.script_has_bindable_var(root) {
                        return None;
                    }
                    legacy.note_plain_root(root);
                    let ev = self.root_ev(root);
                    chains.push((bid, vec![format!("{root}@{ev}")]));
                    bid += 1;
                }
                super::super::TwoWayDest::AttrPath => attr_reverses.push(i),
                super::super::TwoWayDest::None => {}
            }
        }
        self.set_watch_dest_parents(Vec::new());
        for i in attr_reverses {
            let mut dest_segs = self.source_chain_segs(&self.bindings[i].dest)?;
            if let Some(first) = dest_segs.first_mut() {
                *first = legacy.apply(self, first.clone(), 0);
            }
            chains.push((bid, dest_segs));
            bid += 1;
        }
        Some(self.simulate_ids().unwrap_or(chains))
    }

    /// Watcher chains for one binding source (see
    /// [`Self::simple_watcher_chains`]). Literal sources watch
    /// nothing; calls watch their argument dependencies plus their
    /// own `FunctionReturnWatcher` when Java writes it (style/
    /// `[Bindable]` methods, or a trailing member access);
    /// compound `(a) + "…" + (b)` sources contribute one chain per
    /// non-literal part under the same binding id.
    pub(super) fn source_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let source = source.trim();
        if super::watchers_extra::is_literal_source(source) {
            return Some(Vec::new());
        }
        if let Some(chains) = self.repeater_chains(source) {
            return Some(chains);
        }
        if self.is_xml_source(source) {
            let (chain, extras) = self.xml_parts(source)?;
            let mut out = vec![chain];
            out.extend(extras);
            return Some(out);
        }
        if self.parse_cast_prefix(source).is_some() {
            return self.cast_source_chains(source);
        }
        if let Some((path, args)) = parse_call(source) {
            return self.bare_call_chains(&path, &args);
        }
        if let Some(chains) = self.call_result_chains(source) {
            return Some(chains);
        }
        if let Some((elems, method, args)) = parse_member_call(source) {
            return self.member_call_chains(&elems, &method, &args);
        }
        if let Some(segs) = self.source_chain_segs(source) {
            return Some(if segs.is_empty() {
                Vec::new()
            } else {
                vec![segs]
            });
        }
        let parts = split_top_level_plus(source)?;
        if parts.len() == 1 {
            return None;
        }
        let mut out = Vec::new();
        for part in parts {
            let part = part.trim();
            if super::watchers_extra::is_literal_source(part) {
                continue;
            }
            let inner = part
                .strip_prefix('(')
                .and_then(|p| p.strip_suffix(')'))
                .unwrap_or(part);
            out.extend(self.source_chains(inner)?);
        }
        Some(out)
    }

    fn bare_call_chains(&self, path: &str, args: &[String]) -> Option<Vec<Vec<String>>> {
        let mut out = Vec::new();
        if !is_builtin_call_path(path) {
            let info = self.bare_call_fr_info(path);
            if info.written() {
                out.push(vec![super::watchers_extra::fr_segment(
                    path,
                    &info,
                    &self.eval_part(args),
                )]);
            }
        }
        for arg in args {
            out.extend(self.source_chains(arg)?);
        }
        Some(out)
    }

    pub(super) fn member_call_chains(
        &self,
        elems: &[super::member_call::BaseElem],
        method: &str,
        args: &[String],
    ) -> Option<Vec<Vec<String>>> {
        let walk = self.member_base_walk(elems)?;
        let fr_seg = self.member_fr_segment(&walk, elems, method, args);
        let (chain, _) = walk.encode(fr_seg.as_deref());
        let mut out = Vec::new();
        if !chain.is_empty() {
            out.push(chain);
        }
        for arg in args {
            out.extend(self.source_chains(arg)?);
        }
        Some(out)
    }

    /// Encoded watcher segments for one plain-path binding source,
    /// or `None` when the source is outside the covered slice.
    pub(super) fn source_chain_segs(&self, source: &str) -> Option<Vec<String>> {
        if super::watchers_extra::is_literal_source(source) {
            return Some(Vec::new());
        }
        let (segs, index) = split_plain_path(source)?;
        if self.is_xml_root(&segs[0]) {
            return self.xml_parts(source).map(|(chain, _)| chain);
        }
        if index.is_none()
            && segs.len() == 1
            && let Some(seg) = self.root_static_segment(&segs[0])
        {
            return Some(vec![seg]);
        }
        if let Some(infos) = self.plain_infos_from_segs(&segs) {
            let flag_infos: Vec<SegInfo> = infos.iter().map(|(_, info)| info.clone()).collect();
            let flags = effective_flags(&flag_infos);
            if index.is_some()
                && infos
                    .last()
                    .is_some_and(|(_, info)| info.suppressed && !flags[flags.len() - 1])
            {
                // An `[index]` under a suppressed segment never
                // writes (`ArrayElementWatcher.java:43-54`).
                return None;
            }
            let mut encoded: Vec<String> = infos
                .iter()
                .enumerate()
                .map(|(i, (seg, info))| encode_seg(seg, info, flags[i]))
                .collect();
            if let Some(expr) = index {
                encoded.push(format!("[{expr}]"));
            }
            return Some(encoded);
        }
        if index.is_none() {
            return self.static_leaf_segment(&segs).map(|seg| vec![seg]);
        }
        None
    }

    /// Resolved `(name, SegInfo)` pairs for a plain dotted path
    /// (no trailing index), for cast-inner reuse.
    pub(super) fn plain_seg_infos(&self, source: &str) -> Option<Vec<(String, SegInfo)>> {
        let (segs, index) = split_plain_path(source)?;
        if index.is_some() || self.is_xml_root(&segs[0]) {
            return None;
        }
        if segs.len() == 1 && self.root_static_segment(&segs[0]).is_some() {
            return None;
        }
        self.plain_infos_from_segs(&segs)
    }

    /// Resolved segment infos for validated plain-path segments.
    pub(super) fn plain_infos_from_segs(&self, segs: &[String]) -> Option<Vec<(String, SegInfo)>> {
        let mut infos: Vec<(String, SegInfo)> = Vec::with_capacity(segs.len());
        let root_info = self.root_seg_info(&segs[0])?;
        let mut cur_ty = root_info.ty.clone();
        let mut parent_operation = false;
        infos.push((segs[0].clone(), root_info));
        for seg in &segs[1..] {
            let ty = cur_ty.as_deref()?;
            let info = self.seg_info(ty, seg, parent_operation)?;
            parent_operation = info.operation;
            cur_ty.clone_from(&info.ty);
            infos.push((seg.clone(), info));
        }
        Some(infos)
    }
}

/// Split a plain source into dotted segments and an optional
/// trailing `[index]` expression (charset-checked like the
/// reference context encoding allows).
pub(super) fn split_plain_path(source: &str) -> Option<(Vec<String>, Option<String>)> {
    let (path, index) = match source.rsplit_once('[') {
        Some((path, rest)) => {
            let expr = rest.strip_suffix(']')?;
            let expr = expr.trim();
            if expr.is_empty()
                || expr.bytes().any(|c| {
                    !(c.is_ascii_alphanumeric()
                        || matches!(c, b'_' | b'$' | b' ' | b'%' | b'+' | b'-' | b'*' | b'/'))
                })
            {
                return None;
            }
            (path, Some(expr.to_string()))
        }
        None => (source, None),
    };
    let segs: Vec<String> = path.split('.').map(str::to_string).collect();
    if segs
        .iter()
        .any(|s| !super::super::scope::is_valid_identifier(s))
    {
        return None;
    }
    Some((segs, index))
}

/// Segment events encoded as `ev1,!ev2` (`!` = non-committing).
pub(super) fn encode_events(events: &[(String, bool)]) -> String {
    events
        .iter()
        .map(|(name, committing)| {
            if *committing {
                name.clone()
            } else {
                format!("!{name}")
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Split a compound source on top-level `+` (paren/bracket/string
/// aware), for `(a) + "…" + (b)` shapes.
pub(super) fn split_top_level_plus(source: &str) -> Option<Vec<String>> {
    split_top_level(source, '+')
}

/// Split on `sep` at paren/bracket depth 0, outside strings.
pub(super) fn split_top_level(source: &str, sep: char) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut cur = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if in_str {
            cur.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                cur.push(c);
            }
            '(' | '[' => {
                depth += 1;
                cur.push(c);
            }
            ')' | ']' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
                cur.push(c);
            }
            c if c == sep && depth == 0 => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    if in_str || depth != 0 {
        return None;
    }
    parts.push(cur);
    Some(parts)
}

/// Top-level function names the reference never wraps in a
/// `FunctionReturnWatcher` (`watchIdentifier`'s skip list): builtin
/// conversions/casts and global helpers. `String` joins via the
/// cast branch (class-name calls skip FR creation); other class
/// casts are approximated by this list only.
pub(super) fn is_builtin_call_path(path: &str) -> bool {
    matches!(
        path,
        "Array"
            | "Boolean"
            | "decodeURI"
            | "decodeURIComponent"
            | "encodeURI"
            | "encodeURIComponent"
            | "escape"
            | "int"
            | "isFinite"
            | "isNaN"
            | "isXMLName"
            | "Number"
            | "Object"
            | "String"
            | "parseFloat"
            | "parseInt"
            | "trace"
            | "uint"
            | "unescape"
            | "XML"
            | "XMLList"
    )
}

/// Parse a bare-identifier call `name(args…)`: the callee path and
/// its top-level comma-split arguments (empty for `name()`). The
/// callee must be one plain identifier: a composed source such as
/// `"Go " + (who)` starts with a parenthesized span but is an
/// additive expression, not a call, and must not consume a
/// `FunctionReturnWatcher` id (`DataBindingFirstPassEvaluator`
/// walks the parsed AST, where the top node distinguishes the two).
pub(super) fn parse_call(source: &str) -> Option<(String, Vec<String>)> {
    parse_call_full(source)
        .filter(|(path, _)| !path.contains('.') && super::super::scope::is_valid_identifier(path))
}

/// Parse any dotted-path call `path(args…)`: callee path string
/// (segments and trailing `[index]`s as written) and arguments.
pub(super) fn parse_call_full(source: &str) -> Option<(String, Vec<String>)> {
    let open = source.find('(')?;
    let path = source[..open].trim();
    if path.is_empty() {
        return None;
    }
    let inner = source[open + 1..].strip_suffix(')')?;
    let args = if inner.trim().is_empty() {
        Vec::new()
    } else {
        split_top_level(inner, ',')?
    };
    Some((path.to_string(), args))
}
