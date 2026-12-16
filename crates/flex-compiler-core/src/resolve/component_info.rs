//! MXML component views: merged property/style/effect tables for one class.
//!
//! Java counterpart: the `TypeTable`/`ClassInfo` half of `MXMLCompiler`'s
//! builder — the reference resolves every MXML attribute against the
//! component type (property, effect, style, or error), reading member
//! types, `PercentProxy`, `[DefaultProperty]`, `[Style]`, `[Exclude]` and
//! `[Effect]` metadata through the whole inheritance chain. This builds
//! the same merged view from SWC ABC traits (see
//! [`super::abc_parse`]); anything unresolvable answers `None` (the
//! lowering stays silent, as before).

use std::collections::HashSet;

use flex_mxml::r#gen::{ComponentInfo, PropertyInfo};

use super::abc_parse::StoredClass;
use super::abc_tables::AbcMemberTables;

/// Merged [`ComponentInfo`] for `qname` (dotted or colon), walking the
/// base chain and interfaces. Subclass entries win; styles accumulate;
/// effects and excludes union; the nearest `[DefaultProperty]` wins.
/// `None` when the class (or every level of its chain) is unknown.
pub fn component_info(
    tables: &AbcMemberTables<'_>,
    cache: &super::abc_tables::AbcCache,
    qname: &str,
) -> Option<ComponentInfo> {
    component_info_inner(tables, cache, qname, None)
}

/// Merged view with the source-path fallback at every chain level:
/// a level the census does not carry yet (sibling units seed after
/// this document's parse1) folds its `.as` file directly, and the
/// walk continues through its resolved base/interfaces — Java's
/// type table resolves the whole chain through `SourcePath.findFile`
/// (`SourcePath.java:146-163`) regardless of compile order.
#[must_use]
pub fn component_info_with_sources(
    tables: &AbcMemberTables<'_>,
    cache: &super::abc_tables::AbcCache,
    source_path: Option<&crate::SourcePath>,
    qname: &str,
) -> Option<ComponentInfo> {
    component_info_inner(tables, cache, qname, source_path)
}

fn component_info_inner(
    tables: &AbcMemberTables<'_>,
    cache: &super::abc_tables::AbcCache,
    qname: &str,
    source_path: Option<&crate::SourcePath>,
) -> Option<ComponentInfo> {
    let mut info = ComponentInfo::default();
    let mut found = false;
    let mut visited = HashSet::new();
    let head = qname.replace(':', ".");
    let mut stack = vec![head.clone()];
    while let Some(current) = stack.pop() {
        if !visited.insert(current.clone()) {
            continue;
        }
        // Every chain entry past the head is an assignability ancestor.
        if current != head {
            info.ancestors.insert(current.clone());
        }
        let Some((location, canonical)) = tables.owner_def(&current).or_else(|| {
            // Census miss: the sibling file itself is the level
            // (`SourcePath.findFile`, `SourcePath.java:146-163`).
            let file = source_path?.find_file(&current).ok().flatten()?;
            Some((file.to_string_lossy().into_owned(), current.clone()))
        }) else {
            continue;
        };
        // Sibling source classes (`.as` or `.mxml` documents on
        // the source path) fold their parsed traits like SWC
        // classes (Java's type table holds all three; see
        // `source_class`/`mxml_class`).
        let is_source_level = matches!(
            std::path::Path::new(&location)
                .extension()
                .and_then(|ext| ext.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("as" | "mxml")
        );
        if is_source_level {
            // Known-definition probe for wildcard/own-package member
            // type resolution inside the sibling file
            // (`CompilerAPI.hasDefinition`, `:3398-3410`): census hit
            // or a source-path file.
            let known = |qname: &str| -> bool {
                tables.owner_def(qname).is_some()
                    || source_path
                        .is_some_and(|path| path.find_file(qname).ok().flatten().is_some())
            };
            if let Some((base, interfaces)) = super::source_class::merge_source_class_any(
                &mut info,
                &location,
                &canonical,
                Some(&known),
            ) {
                found = true;
                if let Some(base) = base {
                    stack.push(base);
                }
                stack.extend(interfaces);
                if stack.len() > 512 {
                    break;
                }
            }
            continue;
        }
        if !location.to_ascii_lowercase().ends_with(".swc") {
            continue;
        }
        let classes = cache.classes_for(&location);
        let Some(stored) = classes.get(&canonical) else {
            continue;
        };
        found = true;
        merge_stored(&mut info, stored);
        if let Some(base) = &stored.base {
            stack.push(base.clone());
        }
        stack.extend(stored.interfaces.iter().cloned());
        if stack.len() > 512 {
            break;
        }
    }
    found.then_some(info)
}

/// Merged view for one sibling `.as` source class file (the
/// source-path fallback when the definition census does not carry
/// the class yet — sibling units seed after this document's
/// parse1). `None` when the file defines no such class.
#[must_use]
pub fn source_class_info(location: &str, qname: &str) -> Option<ComponentInfo> {
    let mut info = ComponentInfo::default();
    super::source_class::merge_source_class_any(&mut info, location, qname, None)?;
    Some(info)
}

/// One chain level of a sibling `.as` source class: the merged member
/// view plus its resolved direct base and interfaces, for callers
/// that walk the chain themselves (the binding-validation scope,
/// which runs before sibling units seed the census `component_info`
/// consults). `None` when the file defines no such class.
#[must_use]
pub fn source_class_extent(
    location: &str,
    qname: &str,
) -> Option<(ComponentInfo, Option<String>, Vec<String>)> {
    let mut info = ComponentInfo::default();
    let (base, interfaces) =
        super::source_class::merge_source_class_any(&mut info, location, qname, None)?;
    Some((info, base, interfaces))
}

/// Fold one method trait into the merged view. Java `findEvents`
/// method branch (`DataBindingFirstPassEvaluator.java:990-1011`):
/// method `[Bindable]` events and the `style="true"` marker decide
/// written `FunctionReturnWatcher`s.
fn merge_method_member(info: &mut ComponentInfo, member: &super::abc_parse::MemberInfo) {
    info.methods.insert(member.name.clone());
    if let Some(ret) = &member.type_name {
        info.method_return_types
            .entry(member.name.clone())
            .or_insert_with(|| ret.clone());
    }
    if member.bindable_style {
        info.style_methods.insert(member.name.clone());
    }
    if !member.bindable_events.is_empty() {
        let slot = info
            .method_bindable_events
            .entry(member.name.clone())
            .or_default();
        for event in &member.bindable_events {
            if !slot.contains(event) {
                slot.push(event.clone());
            }
        }
    }
}

/// Fold one chain level into the merged view (first writer wins for
/// properties, styles, and the default property; the metadata-presence
/// flags `percent_proxy`/`bindable` union across the chain — an
/// interface declaration visited before the implementing class (e.g.
/// `IFlexDisplayObject.width`) must not shadow `UIComponent.width`'s
/// `[PercentProxy]`).
#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "one fold per metadata kind (members, styles, effects, excludes, default, events, deprecation, flags)"
)]
fn merge_stored(info: &mut ComponentInfo, stored: &StoredClass) {
    for member in &stored.members {
        if member.is_method {
            merge_method_member(info, member);
            continue;
        }
        match info.properties.entry(member.name.clone()) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(PropertyInfo {
                    type_name: member.type_name.clone(),
                    writable: member.writable,
                    percent_proxy: member.percent_proxy,
                    percent_proxy_name: member.percent_proxy_name.clone(),
                    format: member.format.clone(),
                    instance_type: member.instance_type.clone(),
                    array_element_type: member.array_element_type.clone(),
                    bindable: member.bindable,
                    bindable_events: member.bindable_events.clone(),
                    is_const: member.is_const,
                    is_static: member.is_static,
                    is_getter: member.is_getter,
                    is_setter: member.is_setter,
                });
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                let existing = slot.get_mut();
                // Writability unions across the chain: Java pairs a
                // getter found at one level with a setter found in a
                // superclass before deciding read-only
                // (`TypeTable.getProperty` superclass `findSetter`
                // search + `PropertyHelper` readOnly rule,
                // `TypeTable.java:349-395,927-937`), so an interface
                // getter visited first must not shadow a class setter.
                existing.writable |= member.writable;
                existing.percent_proxy |= member.percent_proxy;
                if existing.percent_proxy_name.is_none() {
                    existing
                        .percent_proxy_name
                        .clone_from(&member.percent_proxy_name);
                }
                if existing.format.is_none() {
                    existing.format.clone_from(&member.format);
                }
                if existing.instance_type.is_none() {
                    existing.instance_type.clone_from(&member.instance_type);
                }
                if existing.array_element_type.is_none() {
                    existing
                        .array_element_type
                        .clone_from(&member.array_element_type);
                }
                existing.bindable |= member.bindable;
                // Const/static flags union across the same-name merge
                // (see `merge_member`): static-class lookups consult
                // them, instance segment resolution does not.
                existing.is_const |= member.is_const;
                existing.is_static |= member.is_static;
                existing.is_getter |= member.is_getter;
                existing.is_setter |= member.is_setter;
                for event in &member.bindable_events {
                    if !existing.bindable_events.contains(event) {
                        existing.bindable_events.push(event.clone());
                    }
                }
            }
        }
    }
    for (name, type_name, format) in &stored.meta.styles {
        info.styles
            .entry(name.clone())
            .or_insert_with(|| type_name.clone());
        info.style_formats
            .entry(name.clone())
            .or_insert_with(|| format.clone());
    }
    for effect in &stored.meta.effects {
        info.effects.insert(effect.clone());
    }
    for (name, kind) in &stored.meta.excludes {
        if !info
            .excludes
            .iter()
            .any(|(known, known_kind)| known == name && known_kind == kind)
        {
            info.excludes.push((name.clone(), kind.clone()));
        }
    }
    if info.default_property.is_none() {
        info.default_property
            .clone_from(&stored.meta.default_property);
    }
    for event in &stored.meta.events {
        info.events.insert(event.clone());
    }
    for (event, ty) in &stored.meta.event_types {
        info.event_types
            .entry(event.clone())
            .or_insert_with(|| ty.clone());
    }
    info.imxmlobject |= stored.meta.imxmlobject;
    if info.deprecated.is_none()
        && let Some((since, replacement, message)) = &stored.meta.deprecated
    {
        info.deprecated = Some(flex_mxml::r#gen::DeprecatedInfo {
            since: since.clone(),
            replacement: replacement.clone(),
            message: message.clone(),
        });
    }
    merge_class_bindable(info, stored);
    // `[Frame(factoryClass)]` nearest in the chain wins (Java
    // `TypeTable.getLoaderClass` metadata lookup inherits).
    if info.frame_factory_class.is_none() {
        info.frame_factory_class
            .clone_from(&stored.meta.frame_factory_class);
    }
}

/// Fold one chain level's class-level `[Bindable]` metadata
/// (Java `getMetaData(BINDABLE, true)`, `:903-904`).
fn merge_class_bindable(info: &mut ComponentInfo, stored: &StoredClass) {
    if stored.meta.bindable {
        info.class_bindable = true;
    }
    for event in &stored.meta.bindable_events {
        if !info.class_bindable_events.contains(event) {
            info.class_bindable_events.push(event.clone());
        }
    }
}

/// `[Bindable]` change events of one trait, deduplicated in encounter
/// order (Java `addBindables`/`getEventName`: `event=` attr or single
/// positional param, else the `propertyChange` default; `style=true`
/// entries contribute none).
pub(super) fn bindable_events_of(
    pool: &super::abc_parse::Pool,
    abc: &swf::avm2::types::AbcFile,
    trait_ref: &swf::avm2::types::Trait,
) -> Vec<(String, bool)> {
    use super::abc_parse::pool_str;
    let mut events: Vec<(String, bool)> = Vec::new();
    for index in &trait_ref.metadata {
        let Some(entry) = abc.metadata.get(index.0 as usize) else {
            continue;
        };
        if pool_str(pool, entry.name).as_deref() != Some("Bindable") {
            continue;
        }
        let item = |key: &str| {
            entry.items.iter().find_map(|item| {
                (pool_str(pool, item.key).as_deref() == Some(key))
                    .then(|| pool_str(pool, item.value))
                    .flatten()
            })
        };
        if item("style").as_deref() == Some("true") {
            continue;
        }
        let event = if let Some(name) = item("event") {
            Some(name)
        } else {
            let positional: Vec<String> = entry
                .items
                .iter()
                .filter(|item| pool_str(pool, item.key).is_none_or(|key| key.is_empty()))
                .filter_map(|item| pool_str(pool, item.value))
                .collect();
            match positional.as_slice() {
                [only] if only != "Bindable" => Some(only.clone()),
                _ => None,
            }
        };
        let event = event.unwrap_or_else(|| "propertyChange".to_string());
        if !events.contains(&(event.clone(), true)) {
            events.push((event, true));
        }
    }
    events
}
