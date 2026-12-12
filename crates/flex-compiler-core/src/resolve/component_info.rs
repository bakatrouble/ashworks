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

use flex_mxml::gen::{ComponentInfo, PropertyInfo};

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
        let Some((location, canonical)) = tables.owner_def(&current) else {
            continue;
        };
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

/// Fold one chain level into the merged view (first writer wins for
/// properties, styles, and the default property; the metadata-presence
/// flags `percent_proxy`/`bindable` union across the chain — an
/// interface declaration visited before the implementing class (e.g.
/// `IFlexDisplayObject.width`) must not shadow `UIComponent.width`'s
/// `[PercentProxy]`).
fn merge_stored(info: &mut ComponentInfo, stored: &StoredClass) {
    for member in &stored.members {
        if member.is_method {
            info.methods.insert(member.name.clone());
            continue;
        }
        match info.properties.entry(member.name.clone()) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(PropertyInfo {
                    type_name: member.type_name.clone(),
                    writable: member.writable,
                    percent_proxy: member.percent_proxy,
                    bindable: member.bindable,
                });
            }
            std::collections::hash_map::Entry::Occupied(mut slot) => {
                let existing = slot.get_mut();
                existing.percent_proxy |= member.percent_proxy;
                existing.bindable |= member.bindable;
            }
        }
    }
    for (name, type_name) in &stored.meta.styles {
        info.styles
            .entry(name.clone())
            .or_insert_with(|| type_name.clone());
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
    if info.deprecated.is_none() {
        if let Some((since, replacement, message)) = &stored.meta.deprecated {
            info.deprecated = Some(flex_mxml::gen::DeprecatedInfo {
                since: since.clone(),
                replacement: replacement.clone(),
                message: message.clone(),
            });
        }
    }
    if stored.meta.bindable {
        info.class_bindable = true;
    }
}
