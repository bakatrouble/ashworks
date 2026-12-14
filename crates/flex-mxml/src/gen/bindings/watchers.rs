//! Watcher-chain specs for the companion `_WatcherSetupUtil` unit
//! (the `simple_watcher_chains` eligibility slice).

use super::SegEvents;
use super::member_call::parse_member_call;

impl super::super::Codegen<'_> {
    /// Watcher specs for the companion `_WatcherSetupUtil` unit when
    /// every binding source is a plain dotted property path
    /// (`WatcherSetupUtil.vm` `writePropertyWatcher` shape), optionally
    /// with one trailing `[index]` segment (`writeArrayElementWatcher`;
    /// dot/bracket/paren-free index expressions only, matching the
    /// context encoding). Root-segment change events resolve through
    /// [`Self::root_seg_events`] (Java `findEvents`/`addBindables`/
    /// `getEventName` on the document class: a script `[Bindable]`
    /// var contributes its declared event or the `propertyChange`
    /// default; declared members keep `propertyChange`; otherwise
    /// the root base class's property metadata decides, so inherited
    /// getters with a declared `[Bindable("…")]` event watch that
    /// declared event). Deeper segments resolve their change events
    /// through the component model (`Object`-typed roots and
    /// `ObjectProxy`/`fx:Model` graphs stay `propertyChange`).
    /// XML roots take one `XMLWatcher` segment (`name@xml`) after the
    /// root; deeper segments are re-evaluated by the value closure.
    /// Bare script roots need a `[Bindable]` var. `fx:Binding` two-way
    /// bindings add a root-only destination chain under the next id;
    /// attribute two-way bindings add a full destination chain under
    /// an id appended after every forward entry (the effect/style
    /// attribute gate lives in the builder checks, so only regular
    /// property destinations reach this pass). No-argument call
    /// sources watch nothing. Anything else returns `None` and keeps
    /// the skeleton util. Segments encode as `name@ev1,ev2` (`!`
    /// prefix = non-committing); chains carry their binding id and
    /// are root-ordered by the emitter.
    pub(crate) fn simple_watcher_chains(&self) -> Option<Vec<(usize, Vec<String>)>> {
        if self.bindings.is_empty() {
            return None;
        }
        let mut chains: Vec<(usize, Vec<String>)> = Vec::with_capacity(self.bindings.len());
        let mut bid = 0usize;
        let mut attr_reverses: Vec<usize> = Vec::new();
        for (i, b) in self.bindings.iter().enumerate() {
            let fwd = bid;
            for segs in self.source_chains(&b.source)? {
                chains.push((fwd, segs));
            }
            bid += 1;
            match b.two_way {
                super::super::TwoWayDest::FxRootOnly => {
                    let root = b.dest.split('.').next()?;
                    if !self.members.contains_key(root) && !self.script_has_bindable_var(root) {
                        return None;
                    }
                    let ev = self.root_ev(root);
                    chains.push((bid, vec![format!("{root}@{ev}")]));
                    bid += 1;
                }
                super::super::TwoWayDest::AttrPath => attr_reverses.push(i),
                super::super::TwoWayDest::None => {}
            }
        }
        for i in attr_reverses {
            let dest_segs = self.source_chain_segs(&self.bindings[i].dest)?;
            chains.push((bid, dest_segs));
            bid += 1;
        }
        Some(self.simulate_ids().unwrap_or(chains))
    }

    /// Watcher chains for one binding source: a plain path (or XML
    /// path) is one chain; a call watches only its argument
    /// dependencies (the `FunctionReturnWatcher` itself writes no
    /// self — its children are the argument roots); a compound
    /// `(a) + "…" + (b)` source contributes one chain per
    /// non-literal part under the same binding id.
    fn source_chains(&self, source: &str) -> Option<Vec<Vec<String>>> {
        let source = source.trim();
        if let Some((_path, args)) = parse_call(source) {
            // Bare call: the `FunctionReturnWatcher` writes no self;
            // argument dependencies are the whole watcher set.
            let mut out = Vec::new();
            for arg in &args {
                out.extend(self.source_chains(arg)?);
            }
            return Some(out);
        }
        if let Some((elems, _method, args)) = parse_member_call(source) {
            let walk = self.member_base_walk(&elems)?;
            let mut out = Vec::new();
            if !walk.chain.is_empty() {
                out.push(walk.chain);
            }
            for arg in &args {
                out.extend(self.source_chains(arg)?);
            }
            return Some(out);
        }
        if let Some(segs) = self.source_chain_segs(source) {
            return Some(vec![segs]);
        }
        let mut out = Vec::new();
        for part in split_top_level_plus(source)? {
            let part = part.trim();
            if part.starts_with('"') || super::sim::is_bare_literal(part) {
                continue;
            }
            let inner = part
                .strip_prefix('(')
                .and_then(|p| p.strip_suffix(')'))
                .unwrap_or(part);
            out.push(self.source_chain_segs(inner)?);
        }
        Some(out)
    }

    /// Encoded watcher segments for one binding source (see
    /// [`Self::simple_watcher_chains`]), or `None` when the source is
    /// outside the covered slice.
    pub(super) fn source_chain_segs(&self, source: &str) -> Option<Vec<String>> {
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
        let root = &segs[0];
        if self.xml_roots.contains(root) {
            // Reference watcher tree for an XML source: the root
            // `PropertyWatcher`, then one `XMLWatcher` for the first
            // child segment; deeper segments (and any `[index]`) are
            // re-evaluated by the binding's value closure.
            let ev = self.root_ev(root);
            if segs.len() == 1 {
                return Some(vec![format!("{root}@{ev}")]);
            }
            let seg = &segs[1];
            if !super::super::scope::is_valid_identifier(seg) {
                return None;
            }
            return Some(vec![format!("{root}@{ev}"), format!("{seg}@xml")]);
        }
        let mut encoded: Vec<String> = Vec::with_capacity(segs.len());
        let mut cur_ty: Option<String> = None;
        for (i, seg) in segs.iter().enumerate() {
            if i == 0 {
                let (events, ty) = self.root_seg_events(seg)?;
                cur_ty = ty;
                encoded.push(format!("{seg}@{}", encode_events(&events)));
                continue;
            }
            let ty = cur_ty.as_deref()?;
            let (events, next_ty) = self.seg_events(ty, seg)?;
            encoded.push(format!("{seg}@{}", encode_events(&events)));
            cur_ty = next_ty;
        }
        if let Some(expr) = index {
            encoded.push(format!("[{expr}]"));
        }
        Some(encoded)
    }

    /// Change events (and result type) for one deeper segment on a
    /// `ty`-typed receiver, via the component model.
    pub(super) fn seg_events(&self, ty: &str, seg: &str) -> Option<SegEvents> {
        if ty == "Object" {
            return Some((
                vec![("propertyChange".to_string(), true)],
                Some("Object".to_string()),
            ));
        }
        // `mx.utils.ObjectProxy` receivers (the `fx:Model` graph
        // type): Java `findEvents` marks the segment part of the
        // anonymous object graph and takes the class-level
        // `[Bindable("propertyChange")]` events for every segment
        // (`DataBindingFirstPassEvaluator.java:877-904`, subclass
        // branch `:898-901`); deeper segments stay ObjectProxy.
        if ty == "mx.utils.ObjectProxy"
            || self
                .opts
                .component_model
                .as_ref()
                .and_then(|model| model.component_info(ty))
                .is_some_and(|info| info.ancestors.contains("mx.utils.ObjectProxy"))
        {
            return Some((
                vec![("propertyChange".to_string(), true)],
                Some(ty.to_string()),
            ));
        }
        let model = self.opts.component_model.as_ref()?;
        let prop = model.component_info(ty)?.properties.get(seg)?.clone();
        if prop.bindable_events.is_empty() {
            return None;
        }
        Some((prop.bindable_events, prop.type_name))
    }

    /// Change events for a root segment (Java
    /// `DataBindingFirstPassEvaluator.findEvents` with the document
    /// class as watched class, lines 873-986: variable metadata
    /// first — a `[Bindable]` script var contributes its
    /// `getEventName` event (lines 178-198) or the
    /// `propertyChange` default (`addBindables`, lines 125-164) —
    /// then, when the name is only an inherited property of the
    /// root base class, that property's getter/setter `[Bindable]`
    /// events from the component model. Declared members are
    /// document variables whose generated declaration carries a
    /// bare `[Bindable]`, so they keep the default. `None` keeps
    /// the segment outside the watcher slice, as before.
    pub(super) fn root_seg_events(&self, name: &str) -> Option<SegEvents> {
        if let Some(events) = self.script_bindable_events(name) {
            return Some((events, None));
        }
        if let Some(member) = self.members.get(name) {
            return Some((
                vec![("propertyChange".to_string(), true)],
                Some(member.ty.clone()),
            ));
        }
        let info = self.component_info_for(&self.root_class)?;
        let prop = info.properties.get(name)?;
        if !prop.bindable_events.is_empty() {
            return Some((prop.bindable_events.clone(), prop.type_name.clone()));
        }
        if prop.bindable || info.class_bindable {
            return Some((
                vec![("propertyChange".to_string(), true)],
                prop.type_name.clone(),
            ));
        }
        None
    }

    /// Encoded root events, defaulting to `propertyChange` where
    /// the shape is already known eligible without a root lookup
    /// (XML roots, two-way reverses, index-expression roots).
    pub(super) fn root_ev(&self, name: &str) -> String {
        self.root_seg_events(name).map_or_else(
            || "propertyChange".to_string(),
            |(events, _)| encode_events(&events),
        )
    }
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
fn split_top_level(source: &str, sep: char) -> Option<Vec<String>> {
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
