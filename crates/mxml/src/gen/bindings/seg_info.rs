//! Chain-segment resolution shared by every watcher builder
//! (Java `DataBindingFirstPassEvaluator.findEvents`, `:873-1044`):
//! `SegInfo` outcomes, suppressed/effective encoding, and the
//! root/deeper segment walks over the component model.

use super::super::Codegen;
use super::super::model::{ComponentInfo, PropertyInfo};
use super::watchers::encode_events;
use super::watchers_extra::suppressed_segment;

/// One resolved chain segment (Java `findEvents` outcome for a
/// `PropertyWatcher`): change events (empty = the template's `null`
/// object, `WatcherSetupUtil.vm:18-32`), the receiver type for the
/// next segment, the suppress flag (`PropertyWatcher.suppress`,
/// `PropertyWatcher.java:98-101`), and the operation flag
/// (`Watcher.setOperation`, `DataBindingFirstPassEvaluator.java:
/// 1014-1017` — only set on an unresolved segment of an
/// `AbstractService` subclass).
#[derive(Debug, Clone)]
pub(super) struct SegInfo {
    pub events: Vec<(String, bool)>,
    pub ty: Option<String>,
    pub suppressed: bool,
    pub operation: bool,
}

impl SegInfo {
    pub(super) fn written(events: Vec<(String, bool)>, ty: Option<String>) -> Self {
        SegInfo {
            events,
            ty,
            suppressed: false,
            operation: false,
        }
    }
}

/// Encoded segment for `info` at effective-written state `effective`:
/// a suppressed segment with no effectively-written descendant stays
/// the silent `~suppressed~{name}` marker (its id is consumed but
/// nothing is written); an effectively-written suppressed segment
/// writes itself with its (possibly null) events
/// (`PropertyWatcher.shouldWriteSelf`, `PropertyWatcher.java:39-62`).
pub(super) fn encode_seg(name: &str, info: &SegInfo, effective: bool) -> String {
    if info.suppressed && !effective {
        return suppressed_segment(name);
    }
    let ev = if info.events.is_empty() {
        "-".to_string()
    } else {
        encode_events(&info.events)
    };
    format!("{name}@{ev}")
}

/// Effective-written flags for one linear chain, last segment first:
/// a segment writes iff it is not suppressed, or any later segment
/// (a property/FR descendant — array-element segments never cause a
/// parent write, `PropertyWatcher.java:50-57`) effectively writes.
pub(super) fn effective_flags(infos: &[SegInfo]) -> Vec<bool> {
    let mut flags = vec![false; infos.len()];
    let mut descendant = false;
    for i in (0..infos.len()).rev() {
        flags[i] = !infos[i].suppressed || descendant;
        descendant = flags[i];
    }
    flags
}

/// Suppression for a harvested property segment (`findEvents`
/// const branch `:921-945` + no-events branch `:1018-1043`): a
/// const suppresses, a writable eventless property suppresses.
/// The inherited `Object.length` static const is the Java
/// exception (declaring class `Object`): it never suppresses
/// on const grounds — with no events found the segment still
/// suppresses by the no-events branch, with class events it
/// writes them. The merged model cannot always distinguish an
/// own static const `length` from the inherited twin; the
/// static-const shape is the inherited one's.
fn prop_suppressed(seg: &str, prop: &PropertyInfo, events_empty: bool) -> bool {
    let getter_only = prop.is_getter && !prop.is_setter;
    if seg == "length" && prop.is_const && prop.is_static && !prop.is_getter {
        return events_empty;
    }
    (prop.is_const && !getter_only) || (events_empty && prop.writable)
}

/// Class-level `[Bindable]` events harvested for a class view.
pub(super) fn class_events(info: &ComponentInfo) -> Vec<(String, bool)> {
    info.class_bindable_events.clone()
}

/// `base` events followed by `extra`, deduped (Java adds class-level
/// bindables first, then member events, `:903-916`).
pub(super) fn merge_events(
    base: Vec<(String, bool)>,
    extra: &[(String, bool)],
) -> Vec<(String, bool)> {
    let mut out = base;
    for event in extra {
        if !out.contains(event) {
            out.push(event.clone());
        }
    }
    out
}

impl Codegen<'_> {
    /// `SegInfo` for one deeper segment on a `ty`-typed receiver
    /// (Java `findEvents`, `:873-1044`, over the harvested model):
    /// a child of an operation watcher takes `resultForBinding`
    /// and keeps the receiver type (the `getRef` fallback,
    /// `:1054-1099`); an unresolved segment on an
    /// `AbstractService` subclass becomes an operation watcher
    /// (`:1014-1017`) with the class-level events; const/writable
    /// eventless segments suppress; getter-only eventless segments
    /// write with null events (`:978-984`). `None` for shapes the
    /// model cannot resolve (unknown receiver/property).
    pub(super) fn seg_info(&self, ty: &str, seg: &str, parent_operation: bool) -> Option<SegInfo> {
        if parent_operation {
            return Some(SegInfo {
                events: vec![("resultForBinding".to_string(), true)],
                ty: Some(ty.to_string()),
                suppressed: false,
                operation: false,
            });
        }
        if ty == "Object" || ty == "*" {
            return Some(SegInfo::written(Vec::new(), Some(ty.to_string())));
        }
        // `Array` receivers are strongly typed (`findEvents`
        // `:1018-1043`): `length` is a getter-only bypass writing
        // null events (`:980-984`); every other segment (missing
        // property, or a method with no bindable events, `:1002-1010`)
        // suppresses. Repeater-child members read as `Array` here
        // because the generated document class declares them so
        // (`InitializedPropertyDeclaration.java:57`).
        if ty == "Array" {
            if seg == "length" {
                return Some(SegInfo::written(Vec::new(), Some("int".to_string())));
            }
            return Some(SegInfo {
                events: Vec::new(),
                ty: None,
                suppressed: true,
                operation: false,
            });
        }
        // `mx.utils.ObjectProxy` receivers (the `fx:Model` graph
        // type) keep the class-level `propertyChange` events for
        // every segment (`:877-904`).
        if ty == "mx.utils.ObjectProxy"
            || self
                .opts
                .component_model
                .as_ref()
                .and_then(|model| model.component_info(ty))
                .is_some_and(|info| info.ancestors.contains("mx.utils.ObjectProxy"))
        {
            return Some(SegInfo::written(
                vec![("propertyChange".to_string(), true)],
                Some(ty.to_string()),
            ));
        }
        let model = self.opts.component_model.as_ref()?;
        let info = model.component_info(ty)?;
        if let Some(prop) = info.properties.get(seg) {
            let events = merge_events(class_events(&info), &prop.bindable_events);
            let suppressed = prop_suppressed(seg, prop, events.is_empty());
            return Some(SegInfo {
                events,
                ty: prop.type_name.clone(),
                suppressed,
                operation: false,
            });
        }
        if info.methods.contains(seg) {
            let mut events = class_events(&info);
            if let Some(extra) = info.method_bindable_events.get(seg) {
                events = merge_events(events, extra);
            }
            return Some(SegInfo {
                events: events.clone(),
                ty: info.method_return_types.get(seg).cloned(),
                suppressed: events.is_empty(),
                operation: false,
            });
        }
        if ty == "mx.rpc.AbstractService" || info.ancestors.contains("mx.rpc.AbstractService") {
            return Some(SegInfo {
                events: class_events(&info),
                ty: Some(ty.to_string()),
                suppressed: false,
                operation: true,
            });
        }
        None
    }

    /// `SegInfo` for a document-root segment (Java `findEvents` with
    /// the document class as watched class, `:873-986`): declared
    /// members keep the generated `[Bindable]` default; script vars
    /// take their declared events (a plain var suppresses, with the
    /// document-class events merged first); script getters follow
    /// the getter/setter rule; otherwise the root base class's
    /// harvested property decides. `None` keeps the segment outside
    /// the watcher slice (unknown root).
    pub(super) fn root_seg_info(&self, name: &str) -> Option<SegInfo> {
        if let Some(member) = self.members.get(name) {
            // The document-class trait type is what the evaluator
            // resolves against: repeater-child members declare as
            // `Array` (`InitializedPropertyDeclaration.java:57`), so
            // deeper segments resolve on `Array`, not the model class.
            let ty = if member.repeater_array {
                "Array".to_string()
            } else {
                member.ty.clone()
            };
            return Some(SegInfo::written(
                vec![("propertyChange".to_string(), true)],
                Some(ty),
            ));
        }
        if let Some(decl) = self.script_var_decl(name)
            && !decl.is_static
        {
            let events = merge_events(self.doc_class_events(), &decl.events);
            let suppressed = decl.is_const || events.is_empty();
            return Some(SegInfo {
                events,
                ty: decl.ty,
                suppressed,
                operation: false,
            });
        }
        if let Some(info) = self.script_getter_info(name) {
            let events = merge_events(self.doc_class_events(), &info.events);
            let suppressed = info.suppressed && events.is_empty();
            return Some(SegInfo {
                events,
                ty: info.ty,
                suppressed,
                operation: false,
            });
        }
        let info = self.component_info_for(&self.root_class)?;
        let prop = info.properties.get(name)?;
        let events = merge_events(class_events(&info), &prop.bindable_events);
        let suppressed = prop_suppressed(name, prop, events.is_empty());
        Some(SegInfo {
            events,
            ty: prop.type_name.clone(),
            suppressed,
            operation: false,
        })
    }

    /// Encoded root events, defaulting to `propertyChange` where
    /// the shape is already known eligible without a root lookup
    /// (XML roots, two-way reverses, index-expression roots) —
    /// a suppressed root encodes its silent marker instead.
    pub(super) fn root_ev(&self, name: &str) -> String {
        match self.root_seg_info(name) {
            Some(info) if !info.suppressed => {
                if info.events.is_empty() {
                    "-".to_string()
                } else {
                    encode_events(&info.events)
                }
            }
            Some(_) | None => "propertyChange".to_string(),
        }
    }

    /// Encoded root segment string (suppressed marker or
    /// `name@{events}`) for dependency roots (index expressions,
    /// XML predicate identifiers).
    pub(super) fn root_seg_encode(&self, name: &str) -> String {
        match self.root_seg_info(name) {
            Some(info) => encode_seg(name, &info, !info.suppressed),
            // Unknown root on the document class: Java suppresses
            // it (`:1018-1043`, document class is not `Object`).
            None => suppressed_segment(name),
        }
    }
}
