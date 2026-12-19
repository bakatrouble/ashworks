//! Class-level metadata harvest for the catalog.

use super::CatalogClassMeta;
use super::member::{md_item, md_positional, meta_entry};
use crate::constant_pool::ConstantPool;
use crate::model::{Abc, Trait};

use super::qname::pool_str;

/// Fold one trait's metadata into class-level meta. Property-level
/// entries are ignored unless `class_level` (script traits).
pub(crate) fn harvest_class_meta(
    pool: &ConstantPool,
    abc: &Abc,
    t: &Trait,
    meta: &mut CatalogClassMeta,
    class_level: bool,
) {
    for md in meta_entry(abc, t) {
        let name = pool_str(pool, md.name).unwrap_or_default();
        let positional = md_positional(pool, md);
        match name.as_str() {
            "DefaultProperty" => {
                if meta.default_property.is_none() {
                    meta.default_property =
                        md_item(pool, md, "").or_else(|| positional.first().cloned());
                }
            }
            "Style" => {
                if let Some(style) = md_item(pool, md, "name")
                    && !meta.styles.iter().any(|(known, _, _)| *known == style)
                {
                    meta.styles.push((
                        style,
                        md_item(pool, md, "type"),
                        md_item(pool, md, "format"),
                    ));
                }
            }
            "Exclude" => {
                if let (Some(excluded), Some(kind)) =
                    (md_item(pool, md, "name"), md_item(pool, md, "kind"))
                    && !meta
                        .excludes
                        .iter()
                        .any(|(n, k)| n == &excluded && k == &kind)
                {
                    meta.excludes.push((excluded, kind));
                }
            }
            "Effect" => {
                if let Some(effect) = md_item(pool, md, "name")
                    && !meta.effects.contains(&effect)
                {
                    meta.effects.push(effect);
                }
            }
            "Event" => {
                if let Some(event) = md_item(pool, md, "name") {
                    let ty = md_item(pool, md, "type")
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
                if meta.frame_factory_class.is_none() {
                    meta.frame_factory_class = md_item(pool, md, "factoryClass");
                }
            }
            "Deprecated" if class_level => {
                if meta.deprecated.is_none() {
                    meta.deprecated = Some((
                        md_item(pool, md, "since"),
                        md_item(pool, md, "replacement"),
                        md_item(pool, md, "message").or_else(|| positional.first().cloned()),
                    ));
                }
            }
            "Bindable" if class_level => {
                meta.bindable = true;
                if md_item(pool, md, "style").as_deref() == Some("true") {
                    continue;
                }
                let event = md_item(pool, md, "event")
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
