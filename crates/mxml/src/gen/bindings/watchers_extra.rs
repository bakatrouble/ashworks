//! Extended watcher shapes: literal sources (no watcher), class-rooted
//! static leaves (suppressed id or written static), written
//! `FunctionReturnWatcher`s (style/`[Bindable]` methods), and the
//! `SegInfo` segment resolution every chain builder shares (Java
//! `DataBindingFirstPassEvaluator.findEvents`, `:873-1044`).
//! Encodings for the compiler-core emitter: `~suppressed~{name}`,
//! `~{fn}~{events}~{style}~{eval}` (eval escapes `. ; | #` as
//! U+0001..U+0004), `${class}~{name}@{events}` (`@-` = null events).

use super::super::Codegen;
use super::super::model::ComponentInfo;
pub(super) use super::seg_info::{
    SegInfo, class_events, effective_flags, encode_seg, merge_events,
};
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
    /// traits; class-level `[Bindable]` events first,
    /// `DataBindingFirstPassEvaluator.java:903-904`). Unknown methods
    /// stay unwritten (`FunctionReturnWatcher.java:43-46`).
    pub(super) fn bare_call_fr_info(&self, fn_name: &str) -> FrInfo {
        if let Some(info) = self.script_method_fr_info(fn_name) {
            return info;
        }
        let Some(info) = self.component_info_for(&self.root_class) else {
            return FrInfo::default();
        };
        Self::fr_info_for(&info, fn_name)
    }

    /// FR facts for a member call `base.fn(…)` whose base type is
    /// `base_ty` (the same `findEvents` rules on that type).
    pub(super) fn member_call_fr_info(&self, base_ty: &str, fn_name: &str) -> FrInfo {
        let Some(info) = self.component_info_for(base_ty) else {
            return FrInfo::default();
        };
        Self::fr_info_for(&info, fn_name)
    }

    fn fr_info_for(info: &ComponentInfo, fn_name: &str) -> FrInfo {
        let mut events = class_events(info);
        if let Some(extra) = info.method_bindable_events.get(fn_name) {
            events = merge_events(events, extra);
        }
        FrInfo {
            events,
            style: info.style_methods.contains(fn_name),
        }
    }

    /// Declared return type of a model method on `ty` (or a script
    /// method on the document), for member access on a call result.
    pub(super) fn method_return_type(&self, ty: &str, fn_name: &str) -> Option<String> {
        if ty == self.root_class
            && let Some(ret) = self.script_method_return(fn_name)
        {
            return Some(ret);
        }
        self.component_info_for(ty)?
            .method_return_types
            .get(fn_name)
            .cloned()
    }

    /// Static-class leaf segment for a dotted source whose root is
    /// a class name (short form only). Java evaluates the selector
    /// on the class as a root watcher keyed `Class.member`
    /// (`watchRootProperty`, `:1526-1567`): a const member suppresses
    /// (`:921-933`), a writable member with no events suppresses
    /// (`:1018-1043`), a getter-only member without events writes a
    /// `StaticPropertyWatcher` with null events (getter bypass,
    /// `:978-984`; static check `:958`), and any other found member
    /// writes with its events. An unknown member on a known class
    /// suppresses the same way (no source found, `:1030-1043`).
    pub(super) fn static_leaf_segment(&self, segs: &[String]) -> Option<String> {
        if segs.len() != 2 {
            return None;
        }
        let qualified = self.short_class_qname(&segs[0])?;
        let member = &segs[1];
        if let Some(info) = self.component_info_for(&qualified) {
            match info.properties.get(member) {
                Some(prop) if prop.is_static => {
                    let events = merge_events(class_events(&info), &prop.bindable_events);
                    if prop.is_const || (events.is_empty() && prop.writable) {
                        return Some(suppressed_key_segment(&format!("{qualified}.{member}")));
                    }
                    return Some(static_segment(
                        member,
                        (qualified != self.root_class).then_some(qualified.as_str()),
                        &events,
                    ));
                }
                Some(_) => return None,
                None => return Some(suppressed_key_segment(&format!("{qualified}.{member}"))),
            }
        }
        // No model view of the class: the import evidence above is
        // all the document scope offers (the suppressed shape).
        Some(suppressed_key_segment(&format!("{}.{}", segs[0], member)))
    }

    /// Written/suppressed segment for a bare document-class static
    /// leaf (model trait on the root base chain, or a script
    /// `static var`/getter declaration). The class slot carries the
    /// qualified document class so the emitter writes the template's
    /// `import <DocClass>` + `updateParent(<DocClass>)` bottom
    /// (`WatcherSetupUtil.vm:93-95`) while still passing
    /// `staticPropertyGetter` (`WatcherSetupUtil.vm:133-141`).
    pub(super) fn root_static_segment(&self, name: &str) -> Option<String> {
        if self.members.contains_key(name) {
            return None;
        }
        if self
            .script_var_decl(name)
            .is_some_and(|decl| !decl.is_static)
        {
            return None;
        }
        let doc_class = self.doc_class_qname();
        if let Some(info) = self.component_info_for(&self.root_class)
            && let Some(prop) = info.properties.get(name)
            && prop.is_static
        {
            let events = merge_events(class_events(&info), &prop.bindable_events);
            if prop.is_const || (events.is_empty() && prop.writable) {
                return Some(suppressed_segment(name));
            }
            return Some(static_segment(name, Some(&doc_class), &events));
        }
        let info = self.script_static_info(name)?;
        let mut events = self.doc_class_events();
        events = merge_events(events, &info.events);
        let suppressed = info.suppressed && events.is_empty();
        if suppressed {
            return Some(suppressed_segment(name));
        }
        Some(static_segment(name, Some(&doc_class), &events))
    }

    /// Qualified document class name (`package.Class` or bare).
    pub(super) fn doc_class_qname(&self) -> String {
        if self.opts.package.is_empty() {
            self.opts.class_name.clone()
        } else {
            format!("{}.{}", self.opts.package, self.opts.class_name)
        }
    }

    /// Class-level `[Bindable]` events of the document class chain
    /// (the root base class view Java inherits metadata).
    pub(super) fn doc_class_events(&self) -> Vec<(String, bool)> {
        self.component_info_for(&self.root_class)
            .map_or_else(Vec::new, |info| class_events(&info))
    }

    /// Written FR segment for a member call (Java creates the
    /// `FunctionReturnWatcher` for every non-builtin callee; it
    /// writes itself only with children/change events/style —
    /// a suppressed base segment still writes when the FR does,
    /// `PropertyWatcher.java:43-62`). `this.fn(…)` resolves on the
    /// document class like a bare call.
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
            self.member_call_fr_info(walk.base_ty.as_deref()?, method)
        };
        info.written().then(|| {
            if walk.creations.is_empty()
                && let Some(class) = walk.class_base.as_deref()
            {
                fr_segment_classed(method, &info, &self.eval_watcher_segment(args), Some(class))
            } else {
                fr_segment(method, &info, &self.eval_watcher_segment(args))
            }
        })
    }

    /// Always-present FR segment for a member call whose result is
    /// chained (trailing segments make the FR write, or a cast inner
    /// call): same facts as [`Self::member_fr_segment`], classed when
    /// the base is a bare static-class reference.
    pub(super) fn fr_seg_for_walk(
        &self,
        walk: &super::member_call::BaseWalk,
        elems: &[super::member_call::BaseElem],
        method: &str,
        args: &[String],
    ) -> String {
        let info = self.member_fr_info_for(walk, elems, method);
        if walk.creations.is_empty()
            && let Some(class) = walk.class_base.as_deref()
        {
            fr_segment_classed(method, &info, &self.eval_watcher_segment(args), Some(class))
        } else {
            fr_segment(method, &info, &self.eval_watcher_segment(args))
        }
    }

    /// `SegInfo` for a static property of `class` (Java `findEvents`
    /// variable/getter branches on the class as watched class plus
    /// `checkForStaticProperty`, `:939,958,166-173`): const or
    /// writable-without-events suppresses, everything else writes.
    pub(super) fn static_seg_info(&self, class: &str, name: &str) -> Option<SegInfo> {
        let info = self.component_info_for(class)?;
        let prop = info.properties.get(name)?;
        if !prop.is_static {
            return None;
        }
        let events = merge_events(class_events(&info), &prop.bindable_events);
        let suppressed = prop.is_const || (events.is_empty() && prop.writable);
        Some(SegInfo {
            events,
            ty: prop.type_name.clone(),
            suppressed,
            operation: false,
        })
    }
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

/// Suppressed root keyed by a dotted name (`Class.member`, the
/// `watchRootProperty` root key, `:1540`): dots escape as U+0001 so
/// distinct members dedupe separately in the id simulation.
pub(super) fn suppressed_key_segment(key: &str) -> String {
    format!("~suppressed~{}", key.replace('.', "\u{1}"))
}

/// Static-property segment (`${class?}~{name}@{events}`; class dots
/// escape as U+0001, empty class = the legacy document-class slot,
/// `-` = null events).
pub(super) fn static_segment(name: &str, class: Option<&str>, events: &[(String, bool)]) -> String {
    let cls = class.map_or_else(String::new, |c| c.replace('.', "\u{1}"));
    let ev = if events.is_empty() {
        "-".to_string()
    } else {
        encode_events(events)
    };
    format!("${cls}~{name}@{ev}")
}

/// FR segment base (`~{fn}~{events}~{style}~{eval}`, no `:id`).
pub(super) fn fr_segment(fn_name: &str, info: &FrInfo, eval: &str) -> String {
    fr_segment_classed(fn_name, info, eval, None)
}

/// FR segment with an optional class name (`watchExpressionStringAsFunction`
/// sets the watcher's class name when the watcher list is empty and the
/// source type is a static class, `DataBindingFirstPassEvaluator.java:
/// 1401-1436`): appended as a fifth `~`-separated field (class dots escape
/// as U+0001); the emitter writes the `import <Class>` +
/// `updateParent(<Class>)` bottom and passes `null` for the property
/// getter (`WatcherSetupUtil.vm:93-99,108-123`).
pub(super) fn fr_segment_classed(
    fn_name: &str,
    info: &FrInfo,
    eval: &str,
    class: Option<&str>,
) -> String {
    let events = if info.events.is_empty() {
        "-".to_string()
    } else {
        encode_events(&info.events)
    };
    let style = if info.style { "s" } else { "-" };
    let base = format!("~{fn_name}~{events}~{style}~{}", escape_eval(eval));
    match class {
        Some(class) => format!("{base}~{}", class.replace('.', "\u{1}")),
        None => base,
    }
}

/// Class-rooted property-watcher segment (`%{class}~{name}@{events}`):
/// the watcher is a root keyed `Class.property` with the class name set
/// (`watchRootProperty`, `DataBindingFirstPassEvaluator.java:1526-1567`),
/// but unlike a static leaf it is a plain `PropertyWatcher` (the cast
/// trailing-segment shape, `:1054-1099,1214-1242`). Class dots escape as
/// U+0001; `-` = null events.
pub(super) fn classpw_segment(class: &str, name: &str, events: &[(String, bool)]) -> String {
    let ev = if events.is_empty() {
        "-".to_string()
    } else {
        encode_events(events)
    };
    format!("%{}~{name}@{ev}", class.replace('.', "\u{1}"))
}
