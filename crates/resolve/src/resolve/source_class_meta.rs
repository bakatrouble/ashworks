//! Class-level MXML metadata folds for sibling source classes.
//!
//! Mirrors the SWC harvest (`ash_abc_core::catalog (the unified harvest)`
//! feeding `super::component_info::merge_stored`): validation reads
//! sibling `.as` classes through the source fold before their units
//! seed the census, so every class-level metadata kind the harvest
//! records must fold here too — `[Style]`, `[Event]`, `[Effect]`,
//! `[DefaultProperty]`, `[Exclude]`, `[IMXMLObject]`, `[Frame]`,
//! `[Deprecated]` (plus the `[Bindable]` class flags). First writer
//! wins per name (subclass entries, folded first by the chain walk,
//! keep precedence), matching `merge_stored`.

use ash_asc_parser::ast::MetaData;
use ash_mxml::r#gen::{ComponentInfo, DeprecatedInfo};

use super::source_class::{has_meta, meta_events};

/// One metadata item by key (`None` for positional entries).
fn meta_item(meta: &MetaData, key: &str) -> Option<String> {
    meta.items
        .iter()
        .find(|item| item.key.as_deref() == Some(key))
        .map(|item| item.value.clone())
}

/// Fold one class/interface level's metadata into the merged view.
pub(super) fn merge_class_meta(info: &mut ComponentInfo, metas: &[MetaData]) {
    merge_bindable_class_meta(info, metas);
    merge_mxml_class_meta(info, metas);
    merge_ref_class_meta(info, metas);
}

/// `[Bindable]` class flag and class-level bindable events.
fn merge_bindable_class_meta(info: &mut ComponentInfo, metas: &[MetaData]) {
    if has_meta(metas, "Bindable") {
        info.class_bindable = true;
    }
    for event in meta_events(metas, "Bindable", true) {
        if !info.class_bindable_events.contains(&event) {
            info.class_bindable_events.push(event);
        }
    }
}

/// `[Style]`/`[Event]`/`[Effect]`/`[DefaultProperty]`/`[Exclude]`.
fn merge_mxml_class_meta(info: &mut ComponentInfo, metas: &[MetaData]) {
    for meta in metas.iter().filter(|m| m.id == "Style") {
        if let Some(name) = meta_item(meta, "name") {
            info.styles
                .entry(name.clone())
                .or_insert_with(|| meta_item(meta, "type"));
            info.style_formats
                .entry(name)
                .or_insert_with(|| meta_item(meta, "format"));
        }
    }
    for meta in metas.iter().filter(|m| m.id == "Event") {
        if let Some(name) = meta_item(meta, "name") {
            // Java `TypeTable.EventListHelper` defaults the type to
            // `flash.events.Event`; the generator emits dotted names.
            let ty = meta_item(meta, "type")
                .unwrap_or_else(|| "flash.events.Event".to_string())
                .replace(':', ".");
            if info.events.insert(name.clone()) {
                info.event_types.entry(name).or_insert(ty);
            }
        }
    }
    for meta in metas.iter().filter(|m| m.id == "Effect") {
        if let Some(name) = meta_item(meta, "name") {
            info.effects.insert(name);
        }
    }
    if info.default_property.is_none() {
        for meta in metas.iter().filter(|m| m.id == "DefaultProperty") {
            // Positional form (`[DefaultProperty("content")]`): the
            // keyless item, as in `harvest_class_meta`'s ABC
            // empty-key arm.
            let value = meta
                .items
                .iter()
                .find(|item| item.key.as_deref().is_none_or(str::is_empty))
                .map(|item| item.value.clone());
            if value.is_some() {
                info.default_property = value;
                break;
            }
        }
    }
    for meta in metas.iter().filter(|m| m.id == "Exclude") {
        if let (Some(name), Some(kind)) = (meta_item(meta, "name"), meta_item(meta, "kind"))
            && !info
                .excludes
                .iter()
                .any(|(known, known_kind)| known == &name && known_kind == &kind)
        {
            info.excludes.push((name, kind));
        }
    }
}

/// `[IMXMLObject]`/`[Frame(factoryClass)]`/`[Deprecated]`:
/// nearest-in-chain wins for the latter two (Java
/// `TypeTable.hasMetadata(..., true)` / `getLoaderClass`), the
/// interface flag unions up the chain (`merge_stored`).
fn merge_ref_class_meta(info: &mut ComponentInfo, metas: &[MetaData]) {
    if has_meta(metas, "IMXMLObject") {
        info.imxmlobject = true;
    }
    if info.frame_factory_class.is_none() {
        for meta in metas.iter().filter(|m| m.id == "Frame") {
            if let Some(factory) = meta_item(meta, "factoryClass") {
                info.frame_factory_class = Some(factory);
                break;
            }
        }
    }
    if info.deprecated.is_none()
        && let Some(meta) = metas.iter().find(|m| m.id == "Deprecated")
    {
        let message = meta_item(meta, "message").or_else(|| {
            meta.items
                .iter()
                .find(|item| item.key.as_deref().is_none_or(str::is_empty))
                .map(|item| item.value.clone())
        });
        info.deprecated = Some(DeprecatedInfo {
            since: meta_item(meta, "since"),
            replacement: meta_item(meta, "replacement"),
            message,
        });
    }
}
