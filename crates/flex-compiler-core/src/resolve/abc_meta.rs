//! ABC metadata harvest: per-trait `[PercentProxy]` / `[Inspectable]`
//! and class-level `[DefaultProperty]` / `[Style]` / `[Event]` /
//! `[IMXMLObject]` entries. Split from `abc_parse` to keep the file under
//! the repo layout cap; the Java rules are cited at each site.
//!
//! Java: `TypeTable.EventListHelper` (`Event(name,type)`, default
//! `SymbolTable.EVENT`), `TypeTable.PropertyHelper.getPercentProxy`
//! (`getValue(0)`), `PropertyHelper.getInspectable` (`format`),
//! `TypeTable.getStyle` (`format`), `StandardDefs.MD_IMXMLOBJECT`
//! (`ValueInitializer`).

use super::abc_parse::{ClassMeta, MemberInfo, Pool, multiname_qname, pool_str};

/// Fold one trait into a [`MemberInfo`]: slot/const types, getter return
/// and setter parameter types, method tagging, and `PercentProxy`.
pub(crate) fn member_info(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    name: String,
    trait_ref: &swf::avm2::types::Trait,
    is_static: bool,
) -> MemberInfo {
    use swf::avm2::types::TraitKind;
    let mut info = MemberInfo {
        name,
        is_static,
        is_const: matches!(trait_ref.kind, TraitKind::Const { .. }),
        ..MemberInfo::default()
    };
    match &trait_ref.kind {
        TraitKind::Slot { type_name, .. } | TraitKind::Const { type_name, .. } => {
            info.type_name = multiname_qname(pool, *type_name);
            info.writable = matches!(trait_ref.kind, TraitKind::Slot { .. });
        }
        TraitKind::Getter { method, .. } => {
            info.is_getter = true;
            info.type_name = method_return(pool, abc, *method);
        }
        TraitKind::Setter { method, .. } => {
            info.is_setter = true;
            info.type_name = method_param(pool, abc, *method);
            info.writable = true;
        }
        TraitKind::Method { method, .. } => {
            info.is_method = true;
            info.type_name = method_return(pool, abc, *method);
        }
        TraitKind::Function { function, .. } => {
            info.is_method = true;
            info.type_name = method_return(pool, abc, *function);
        }
        TraitKind::Class { .. } => {
            info.is_method = true;
        }
    }
    for index in &trait_ref.metadata {
        let Some(md) = abc.metadata.get(index.0 as usize) else {
            continue;
        };
        let Some(name) = pool_str(pool, md.name) else {
            continue;
        };
        let item = |key: &str| {
            md.items
                .iter()
                .find(|item| pool_str(pool, item.key).as_deref() == Some(key))
                .and_then(|item| pool_str(pool, item.value))
        };
        match name.as_str() {
            "PercentProxy" => {
                info.percent_proxy = true;
                // Java `TypeTable.getPercentProxy` reads `getValue(0)`
                // (the sole positional item, e.g. "percentWidth").
                if info.percent_proxy_name.is_none() {
                    info.percent_proxy_name = md
                        .items
                        .iter()
                        .find(|item| pool_str(pool, item.key).is_none_or(|k| k.is_empty()))
                        .and_then(|item| pool_str(pool, item.value));
                }
            }
            "Inspectable" if info.format.is_none() => {
                info.format = item("format");
            }
            "ArrayElementType" if info.array_element_type.is_none() => {
                // `TypeTable.PropertyHelper.getArrayElementType`: sole
                // positional item, `NameFormatter.toColon`.
                info.array_element_type = md
                    .items
                    .iter()
                    .find(|item| pool_str(pool, item.key).is_none_or(|k| k.is_empty()))
                    .and_then(|item| pool_str(pool, item.value))
                    .map(|value| value.replace(':', "."));
            }
            "InstanceType" if info.instance_type.is_none() => {
                // Java reads the sole positional item and converts it
                // with `NameFormatter.toColon` (TypeTable.java:1079-1086);
                // the port keeps the dotted form its tables use.
                info.instance_type = md
                    .items
                    .iter()
                    .find(|item| pool_str(pool, item.key).is_none_or(|k| k.is_empty()))
                    .and_then(|item| pool_str(pool, item.value))
                    .map(|value| value.replace(':', "."));
            }
            // Java `addBindables` style branch
            // (`DataBindingFirstPassEvaluator.java:137-144`): a
            // `[Bindable(style="true")]` trait contributes no change
            // event (see `bindable_events_of`) but marks the watcher.
            "Bindable" if item("style").as_deref() == Some("true") => {
                info.bindable_style = true;
            }
            _ => {}
        }
    }
    info.bindable = trait_ref.metadata.iter().any(|index| {
        abc.metadata
            .get(index.0 as usize)
            .and_then(|md| pool_str(pool, md.name))
            .is_some_and(|name| name == "Bindable")
    });
    info.bindable_events = super::component_info::bindable_events_of(pool, abc, trait_ref);
    info
}

/// Merge a same-name trait into the accumulated entry (getter/setter
/// pairs): the pair is writable, preferring the getter's type.
pub(crate) fn merge_member(into: &mut MemberInfo, other: &MemberInfo) {
    if other.writable {
        into.writable = true;
    }
    if into.type_name.is_none() {
        into.type_name.clone_from(&other.type_name);
    }
    if other.percent_proxy {
        into.percent_proxy = true;
    }
    if into.percent_proxy_name.is_none() {
        into.percent_proxy_name
            .clone_from(&other.percent_proxy_name);
    }
    if into.format.is_none() {
        into.format.clone_from(&other.format);
    }
    if into.instance_type.is_none() {
        into.instance_type.clone_from(&other.instance_type);
    }
    if into.array_element_type.is_none() {
        into.array_element_type
            .clone_from(&other.array_element_type);
    }
    if other.bindable {
        into.bindable = true;
    }
    // Same-name instance/static traits merge by name (pre-existing
    // harvest shape); the const/static/style flags union so a
    // class-static declaration stays visible to static lookups.
    into.is_const |= other.is_const;
    into.is_static |= other.is_static;
    into.is_getter |= other.is_getter;
    into.is_setter |= other.is_setter;
    into.bindable_style |= other.bindable_style;
    for event in &other.bindable_events {
        if !into.bindable_events.contains(event) {
            into.bindable_events.push(event.clone());
        }
    }
}

/// Declared return type of a method table entry.
fn method_return(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    method: swf::avm2::types::Index<swf::avm2::types::Method>,
) -> Option<String> {
    let entry = abc.methods.get(method.0 as usize)?;
    multiname_qname(pool, entry.return_type)
}

/// Declared type of a method's first parameter (setter value type).
fn method_param(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    method: swf::avm2::types::Index<swf::avm2::types::Method>,
) -> Option<String> {
    let entry = abc.methods.get(method.0 as usize)?;
    let first = entry.params.first()?;
    multiname_qname(pool, first.kind)
}

/// Harvest class-level MXML metadata (`DefaultProperty`, `Style`,
/// `Exclude`, `Effect`) from one trait's metadata entries. Property-level
/// entries (`Inspectable`, `Bindable`, …) are ignored here.
pub(crate) fn harvest_class_meta(
    pool: &Pool,
    abc: &swf::avm2::types::AbcFile,
    trait_ref: &swf::avm2::types::Trait,
    meta: &mut ClassMeta,
    class_level: bool,
) {
    for index in &trait_ref.metadata {
        let Some(entry) = abc.metadata.get(index.0 as usize) else {
            continue;
        };
        let name = pool_str(pool, entry.name).unwrap_or_default();
        let item = |key: &str| {
            entry
                .items
                .iter()
                .find(|item| pool_str(pool, item.key).as_deref() == Some(key))
                .and_then(|item| pool_str(pool, item.value))
        };
        // Unnamed (positional) items carry `key` index 0, which the
        // reader surfaces as an empty name.
        let positional: Vec<String> = entry
            .items
            .iter()
            .filter(|item| pool_str(pool, item.key).is_none_or(|key| key.is_empty()))
            .filter_map(|item| pool_str(pool, item.value))
            .collect();
        match name.as_str() {
            "DefaultProperty" => {
                if meta.default_property.is_none() {
                    meta.default_property = item("").or_else(|| positional.first().cloned());
                }
            }
            "Style" => {
                if let Some(style) = item("name")
                    && !meta.styles.iter().any(|(known, _, _)| *known == style)
                {
                    meta.styles.push((style, item("type"), item("format")));
                }
            }
            "Exclude" => {
                if let (Some(excluded), Some(kind)) = (item("name"), item("kind"))
                    && !meta
                        .excludes
                        .iter()
                        .any(|(n, k)| n == &excluded && k == &kind)
                {
                    meta.excludes.push((excluded, kind));
                }
            }
            "Effect" => {
                if let Some(effect) = item("name")
                    && !meta.effects.contains(&effect)
                {
                    meta.effects.push(effect);
                }
            }
            "Event" => {
                if let Some(event) = item("name") {
                    // Java `TypeTable.EventListHelper` uses
                    // `SymbolTable.EVENT` when `type` is absent and
                    // converts the authored type with `NameFormatter.toColon`.
                    // The generator emits dotted AS3 names (Java
                    // `EventInitializer` applies `NameFormatter.toDot`).
                    let ty = item("type")
                        .unwrap_or_else(|| "flash.events.Event".to_string())
                        .replace(':', ".");
                    if !meta.events.contains(&event) {
                        meta.events.push(event.clone());
                        meta.event_types.push((event, ty));
                    }
                }
            }
            "IMXMLObject" => {
                meta.imxmlobject = true;
            }
            "Frame" => {
                // Java `TypeTable.getLoaderClass` reads the first
                // `[Frame]` entry's `factoryClass` item.
                if meta.frame_factory_class.is_none() {
                    meta.frame_factory_class = item("factoryClass");
                }
            }
            "Deprecated" if class_level => {
                if meta.deprecated.is_none() {
                    meta.deprecated = Some((
                        item("since"),
                        item("replacement"),
                        item("message").or_else(|| positional.first().cloned()),
                    ));
                }
            }
            "Bindable" if class_level => {
                meta.bindable = true;
                // Java `addBindables` (`DataBindingFirstPassEvaluator.java:
                // 125-164,903-904`): `style="true"` contributes no event
                // to a property watcher, `event=`/sole positional names
                // the event, bare defaults to `propertyChange`.
                if item("style").as_deref() == Some("true") {
                    continue;
                }
                let event = item("event")
                    .or_else(|| match positional.as_slice() {
                        [only] if only != "Bindable" => Some(only.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "propertyChange".to_string());
                let event = (event, true);
                if !meta.bindable_events.contains(&event) {
                    meta.bindable_events.push(event);
                }
            }
            _ => {}
        }
    }
}
