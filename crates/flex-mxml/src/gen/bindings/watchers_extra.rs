//! Extended watcher shapes: literal sources (no watcher), class-rooted
//! static leaves (suppressed id), written `FunctionReturnWatcher`s
//! (style/`[Bindable]` methods). Encodings for the compiler-core emitter:
//! `~suppressed~{name}`, `~{fn}~{events}~{style}~{eval}` (eval escapes
//! `. ; | #` as U+0001..U+0004), `${class}~{name}@{events}`.
//! Java: `DataBindingFirstPassEvaluator` + `WatcherSetupUtil.vm`.

use super::super::Codegen;
use super::SegEvents;
use super::watchers::encode_events;

/// Literal with no watcher creation (numbers, strings, top-level
/// constants skipped by `watchIdentifier`, `:1304-1310`).
pub(super) fn is_literal_source(source: &str) -> bool {
    let s = source.trim();
    if s.is_empty() {
        return false;
    }
    if super::sim::is_bare_literal(s) {
        return true;
    }
    if (s.starts_with('"') && s.ends_with('"') && s.len() >= 2)
        || (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2)
    {
        // Single-token string: no unescaped quote of the same kind
        // inside (compound text starts a `+` expression instead).
        let inner = &s[1..s.len() - 1];
        let q = s.chars().next().unwrap_or('"');
        return !inner.contains(q);
    }
    matches!(
        s,
        "true" | "false" | "null" | "undefined" | "Infinity" | "NaN" | "-Infinity"
    )
}

/// Written-FunctionReturnWatcher facts for one callee (Java
/// `findEvents` method branch + `addBindables` style branch,
/// `DataBindingFirstPassEvaluator.java:137-144,990-1011`).
#[derive(Debug, Clone, Default)]
pub(super) struct FrInfo {
    pub events: Vec<(String, bool)>,
    pub style: bool,
}

impl FrInfo {
    /// `FunctionReturnWatcher.shouldWriteSelf`
    /// (`FunctionReturnWatcher.java:43-46`): children (never for the
    /// bare/member shapes encoded here, whose args are separate
    /// roots), change events, or the style flag.
    pub(super) fn written(&self) -> bool {
        self.style || !self.events.is_empty()
    }
}

impl Codegen<'_> {
    /// FR facts for a bare call `fn(…)` on the document: a script
    /// `[Bindable]` method declaration first, then the root class
    /// model (`method_bindable_events`/`style_methods` harvested
    /// traits; a class-level `[Bindable]`
    /// (`DataBindingFirstPassEvaluator.java:903-904`) contributes the
    /// `propertyChange` default). Unknown methods stay unwritten
    /// (Java creates the watcher but never writes it,
    /// `FunctionReturnWatcher.java:43-46`).
    pub(super) fn bare_call_fr_info(&self, fn_name: &str) -> FrInfo {
        if let Some(info) = self.script_method_fr_info(fn_name) {
            return info;
        }
        let Some(info) = self.component_info_for(&self.root_class) else {
            return FrInfo::default();
        };
        let mut out = FrInfo {
            events: info
                .method_bindable_events
                .get(fn_name)
                .cloned()
                .unwrap_or_default(),
            style: info.style_methods.contains(fn_name),
        };
        if info.class_bindable {
            push_event(&mut out.events, "propertyChange".to_string(), true);
        }
        out
    }

    /// FR facts for a member call `base.fn(…)` whose base type is
    /// `base_ty` (the same `findEvents` rules on that type).
    pub(super) fn member_call_fr_info(&self, base_ty: &str, fn_name: &str) -> FrInfo {
        let Some(info) = self.component_info_for(base_ty) else {
            return FrInfo::default();
        };
        let mut out = FrInfo {
            events: info
                .method_bindable_events
                .get(fn_name)
                .cloned()
                .unwrap_or_default(),
            style: info.style_methods.contains(fn_name),
        };
        if info.class_bindable {
            push_event(&mut out.events, "propertyChange".to_string(), true);
        }
        out
    }

    /// `[Bindable]` metadata on a script `function <name>(…)`:
    /// every `[Bindable]` entry since the previous statement end,
    /// parsed like `script_bindable_events` (`style="true"` sets the
    /// style flag, `event=`/positional names the event, bare is the
    /// `propertyChange` default).
    fn script_method_fr_info(&self, fn_name: &str) -> Option<FrInfo> {
        for script in &self.scripts {
            let bytes = script.as_bytes();
            let mut search = 0usize;
            while let Some(at) = find_substr(&script[search..], "function") {
                let start = search + at + "function".len();
                search = start;
                let fstart = start - "function".len();
                if fstart > 0
                    && (bytes[fstart - 1].is_ascii_alphanumeric() || bytes[fstart - 1] == b'_')
                {
                    continue;
                }
                let rest = script[start..].trim_start();
                if !rest.starts_with(fn_name) {
                    continue;
                }
                let tail = &rest[fn_name.len()..];
                if tail.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                    continue;
                }
                if !tail.trim_start().starts_with('(') {
                    continue;
                }
                // Header window: from the previous `;`/`}` to the
                // `function` keyword.
                let head_start = script[..fstart].rfind([';', '}']).map_or(0, |i| i + 1);
                let header = &script[head_start..fstart];
                let mut out = FrInfo::default();
                let mut seen = false;
                let mut hsearch = 0usize;
                while let Some(b) = find_substr(&header[hsearch..], "[Bindable") {
                    seen = true;
                    let inner_start = hsearch + b + "[Bindable".len();
                    hsearch = inner_start;
                    let inner = header[inner_start..].split(']').next().unwrap_or_default();
                    if quoted_item(inner, "style").as_deref() == Some("true") {
                        out.style = true;
                        continue;
                    }
                    let event = quoted_item(inner, "event")
                        .or_else(|| sole_positional_item(inner))
                        .unwrap_or_else(|| "propertyChange".to_string());
                    push_event(&mut out.events, event, true);
                }
                if seen {
                    return Some(out);
                }
            }
        }
        None
    }

    /// Static-class leaf segment for a dotted source whose root is
    /// a class name (short form only): Java evaluates the class
    /// identifier as a root watcher on the document class, finds no
    /// such member there, and suppresses it
    /// (`DataBindingFirstPassEvaluator.java:1018-1043`), while the
    /// static-reference member itself is skipped
    /// (`:688-715,1163-1179`) — one consumed id, nothing written.
    /// A document-class static property reached bare (`{prop}`) is
    /// a written `StaticPropertyWatcher` instead
    /// (`checkForStaticProperty`, `:166-173,939-974`;
    /// `WatcherSetupUtil.vm:126-142`). `None` keeps the source
    /// outside the slice (deeper static paths, unverifiable
    /// members).
    pub(super) fn static_leaf_segment(&self, segs: &[String]) -> Option<String> {
        if segs.len() != 2 {
            return None;
        }
        let qualified = self.short_class_qname(&segs[0])?;
        let member = &segs[1];
        if let Some(info) = self.component_info_for(&qualified) {
            let prop = info.properties.get(member)?;
            if !prop.is_static {
                return None;
            }
            if prop.is_const || (prop.bindable_events.is_empty() && prop.writable) {
                return Some(suppressed_segment(&segs[0]));
            }
            if prop.bindable_events.is_empty() {
                // Getter-only static without events: Java writes it
                // with a null events object
                // (`:980-984,1018-1043` exception); encoding that
                // shape is outside this slice.
                return None;
            }
            return Some(static_segment(
                member,
                (qualified != self.root_class).then_some(qualified.as_str()),
                &prop.bindable_events,
            ));
        }
        // No model view of the class: the import evidence above is
        // all the document scope offers (the suppressed
        // class-identifier watcher shape).
        Some(suppressed_segment(&segs[0]))
    }

    /// Written static segment for a bare document-class static leaf.
    pub(super) fn root_static_segment(&self, name: &str) -> Option<String> {
        if self.members.contains_key(name) || self.script_bindable_events(name).is_some() {
            return None;
        }
        let info = self.component_info_for(&self.root_class)?;
        let prop = info.properties.get(name)?;
        if !prop.is_static || prop.is_const || prop.bindable_events.is_empty() {
            return None;
        }
        Some(static_segment(name, None, &prop.bindable_events))
    }

    /// Written FR segment for a member call, when the base chain is
    /// fully written (a suppressed parent takes Java's
    /// `updateParent` bottom forms, outside this slice) and the
    /// method on the base type is a style/`[Bindable]` method.
    /// `this.fn(…)` resolves on the document class like a bare call.
    pub(super) fn member_fr_segment(
        &self,
        walk: &super::member_call::BaseWalk,
        elems: &[super::member_call::BaseElem],
        method: &str,
        args: &[String],
    ) -> Option<String> {
        let info = if elems.len() == 1
            && elems[0] == super::member_call::BaseElem::Name("this".to_string())
        {
            self.bare_call_fr_info(method)
        } else {
            if !walk.creations.iter().all(|c| c.written_pos().is_some()) {
                return None;
            }
            self.member_call_fr_info(walk.base_ty.as_deref()?, method)
        };
        info.written()
            .then(|| super::watchers_extra::fr_segment(method, &info, &self.eval_part(args)))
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

fn push_event(events: &mut Vec<(String, bool)>, name: String, committing: bool) {
    if !events.contains(&(name.clone(), committing)) {
        events.push((name, committing));
    }
}

fn find_substr(haystack: &str, needle: &str) -> Option<usize> {
    haystack.find(needle)
}

/// Quoted metadata item value (`key="v"` / `key='v'`).
fn quoted_item(inner: &str, key: &str) -> Option<String> {
    let at = inner.find(key)?;
    let rest = inner[at + key.len()..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = rest[1..].split(quote).next()?;
    (!value.is_empty()).then(|| value.to_string())
}

/// Sole positional metadata parameter (`[Bindable("ev")]`).
fn sole_positional_item(inner: &str) -> Option<String> {
    let arg = inner.trim().strip_prefix('(')?.strip_suffix(')')?.trim();
    let quote = arg.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = arg.strip_prefix(quote)?.strip_suffix(quote)?;
    (!value.is_empty() && value != "Bindable" && !value.contains(quote)).then(|| value.to_string())
}

/// Escaped evaluation part for segment transport (context joins use
/// `.`, `;`, `|`, `#` as delimiters; control placeholders decode in
/// the watcher emitter).
pub(super) fn escape_eval(eval: &str) -> String {
    eval.replace('.', "\u{1}")
        .replace(';', "\u{2}")
        .replace('|', "\u{3}")
        .replace('#', "\u{4}")
}

/// Suppressed watcher segment (`~suppressed~{name}`): consumes its
/// explicit id, writes nothing (`PropertyWatcher.suppress`,
/// `PropertyWatcher.java:98-101`).
pub(super) fn suppressed_segment(name: &str) -> String {
    format!("~suppressed~{name}")
}

/// Static-property segment (`${class?}~{name}@{events}`; class dots
/// escape as U+0001, empty class = document class).
pub(super) fn static_segment(name: &str, class: Option<&str>, events: &[(String, bool)]) -> String {
    let cls = class.map_or_else(String::new, |c| c.replace('.', "\u{1}"));
    format!("${cls}~{name}@{}", encode_events(events))
}

/// FR segment base (`~{fn}~{events}~{style}~{eval}`, no `:id`).
pub(super) fn fr_segment(fn_name: &str, info: &FrInfo, eval: &str) -> String {
    let events = if info.events.is_empty() {
        "-".to_string()
    } else {
        encode_events(&info.events)
    };
    let style = if info.style { "s" } else { "-" };
    format!("~{fn_name}~{events}~{style}~{}", escape_eval(eval))
}
