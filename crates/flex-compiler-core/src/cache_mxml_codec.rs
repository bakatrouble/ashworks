//! MXML component-model codec for parsed payloads (slice 8):
//! the harvested `ComponentInfo` views, the known-definitions
//! snapshot, and the seeding-capture symbol pairs, appended at
//! `FLXPARSE`/`FLXANLYZ` v2. Maps/sets encode in sorted order so
//! entries are byte-stable across hash seeds; vec order (merge
//! order) is preserved.

use std::collections::{HashMap, HashSet};

use flex_mxml::r#gen::{ComponentInfo, DeprecatedInfo, PropertyInfo};

use crate::cache_codec::Reader;
use crate::cache_codec::{put_len, put_opt_text, put_pairs, put_text, put_texts};
use crate::cache_payload::StoredProbe;

type Components = Vec<(String, ComponentInfo)>;
type MxmlModel = (Components, Vec<String>, Vec<(String, String)>);

pub(crate) fn put_mxml_model(
    w: &mut Vec<u8>,
    components: &Components,
    known_defs: &[String],
    seeded: &[(String, String)],
) {
    let mut rows: Vec<&(String, ComponentInfo)> = components.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    put_len(w, rows.len());
    for (qname, info) in rows {
        put_text(w, qname);
        put_component_info(w, info);
    }
    let mut known: Vec<&str> = known_defs.iter().map(String::as_str).collect();
    known.sort_unstable();
    put_texts(
        w,
        &known
            .iter()
            .map(|name| (*name).to_string())
            .collect::<Vec<_>>(),
    );
    put_pairs(w, seeded);
}

pub(crate) fn put_parse_probes(w: &mut Vec<u8>, probes: &[StoredProbe]) {
    put_len(w, probes.len());
    for probe in probes {
        put_text(w, &probe.qname);
        w.push(probe.code);
        put_opt_text(w, probe.path.as_ref());
        match probe.content_hash {
            None => w.push(0),
            Some(hash) => {
                w.push(1);
                w.extend_from_slice(&hash.to_le_bytes());
            }
        }
    }
}

fn sorted_keys<V>(map: &HashMap<String, V>) -> Vec<(&String, &V)> {
    let mut rows: Vec<(&String, &V)> = map.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    rows
}

fn put_sorted_texts(w: &mut Vec<u8>, set: &HashSet<String>) {
    let mut rows: Vec<&str> = set.iter().map(String::as_str).collect();
    rows.sort_unstable();
    put_texts(
        w,
        &rows
            .iter()
            .map(|name| (*name).to_string())
            .collect::<Vec<_>>(),
    );
}

fn put_bool_pairs(w: &mut Vec<u8>, pairs: &[(String, bool)]) {
    put_len(w, pairs.len());
    for (name, flag) in pairs {
        put_text(w, name);
        w.push(u8::from(*flag));
    }
}

fn put_opt_pairs(w: &mut Vec<u8>, map: &HashMap<String, Option<String>>) {
    let rows = sorted_keys(map);
    put_len(w, rows.len());
    for (name, value) in rows {
        put_text(w, name);
        put_opt_text(w, value.as_ref());
    }
}

fn put_str_pairs(w: &mut Vec<u8>, map: &HashMap<String, String>) {
    let rows = sorted_keys(map);
    put_len(w, rows.len());
    for (name, value) in rows {
        put_text(w, name);
        put_text(w, value);
    }
}

fn put_property(w: &mut Vec<u8>, property: &PropertyInfo) {
    put_opt_text(w, property.type_name.as_ref());
    put_opt_text(w, property.percent_proxy_name.as_ref());
    put_opt_text(w, property.format.as_ref());
    put_opt_text(w, property.instance_type.as_ref());
    put_opt_text(w, property.array_element_type.as_ref());
    for flag in [
        property.writable,
        property.percent_proxy,
        property.bindable,
        property.is_const,
        property.is_static,
        property.is_getter,
        property.is_setter,
    ] {
        w.push(u8::from(flag));
    }
    put_bool_pairs(w, &property.bindable_events);
}

fn put_component_info(w: &mut Vec<u8>, info: &ComponentInfo) {
    let properties = sorted_keys(&info.properties);
    put_len(w, properties.len());
    for (name, property) in properties {
        put_text(w, name);
        put_property(w, property);
    }
    put_sorted_texts(w, &info.methods);
    let events = sorted_keys(&info.method_bindable_events);
    put_len(w, events.len());
    for (name, pairs) in events {
        put_text(w, name);
        put_bool_pairs(w, pairs);
    }
    put_sorted_texts(w, &info.style_methods);
    put_str_pairs(w, &info.method_return_types);
    put_bool_pairs(w, &info.class_bindable_events);
    put_opt_pairs(w, &info.styles);
    put_opt_pairs(w, &info.style_formats);
    put_sorted_texts(w, &info.effects);
    put_pairs(w, &info.excludes);
    put_opt_text(w, info.default_property.as_ref());
    put_sorted_texts(w, &info.ancestors);
    put_sorted_texts(w, &info.events);
    put_str_pairs(w, &info.event_types);
    w.push(u8::from(info.imxmlobject));
    match &info.deprecated {
        None => w.push(0),
        Some(deprecated) => {
            w.push(1);
            put_opt_text(w, deprecated.since.as_ref());
            put_opt_text(w, deprecated.replacement.as_ref());
            put_opt_text(w, deprecated.message.as_ref());
        }
    }
    w.push(u8::from(info.class_bindable));
    put_opt_text(w, info.frame_factory_class.as_ref());
}

impl Reader<'_> {
    #[allow(
        clippy::option_option,
        reason = "wire decode: absence vs error must stay distinct"
    )]
    fn opt_text(&mut self) -> Option<Option<String>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.text()?)),
            _ => None,
        }
    }

    fn bool_pairs(&mut self) -> Option<Vec<(String, bool)>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let name = self.text()?;
            let flag = match self.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            out.push((name, flag));
        }
        Some(out)
    }

    fn opt_pairs(&mut self) -> Option<HashMap<String, Option<String>>> {
        let count = self.len()?;
        let mut out = HashMap::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let name = self.text()?;
            let value = self.opt_text()?;
            out.insert(name, value);
        }
        Some(out)
    }

    fn str_pairs(&mut self) -> Option<HashMap<String, String>> {
        let count = self.len()?;
        let mut out = HashMap::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let name = self.text()?;
            let value = self.text()?;
            out.insert(name, value);
        }
        Some(out)
    }

    fn property(&mut self) -> Option<PropertyInfo> {
        let type_name = self.opt_text()?;
        let percent_proxy_name = self.opt_text()?;
        let format = self.opt_text()?;
        let instance_type = self.opt_text()?;
        let array_element_type = self.opt_text()?;
        let mut flags = [false; 7];
        for flag in &mut flags {
            *flag = match self.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            };
        }
        Some(PropertyInfo {
            type_name,
            writable: flags[0],
            percent_proxy: flags[1],
            percent_proxy_name,
            format,
            instance_type,
            array_element_type,
            bindable: flags[2],
            bindable_events: self.bool_pairs()?,
            is_const: flags[3],
            is_static: flags[4],
            is_getter: flags[5],
            is_setter: flags[6],
        })
    }

    #[allow(
        clippy::cognitive_complexity,
        reason = "one linear field sequence in wire order"
    )]
    fn component_info(&mut self) -> Option<ComponentInfo> {
        let count = self.len()?;
        let mut properties = HashMap::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let name = self.text()?;
            let property = self.property()?;
            properties.insert(name, property);
        }
        let methods: HashSet<String> = self.texts()?.into_iter().collect();
        let count = self.len()?;
        let mut method_bindable_events = HashMap::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let name = self.text()?;
            let pairs = self.bool_pairs()?;
            method_bindable_events.insert(name, pairs);
        }
        let style_methods: HashSet<String> = self.texts()?.into_iter().collect();
        let method_return_types = self.str_pairs()?;
        let class_bindable_events = self.bool_pairs()?;
        let styles = self.opt_pairs()?;
        let style_formats = self.opt_pairs()?;
        let effects: HashSet<String> = self.texts()?.into_iter().collect();
        let excludes = self.pairs()?;
        let default_property = self.opt_text()?;
        let ancestors: HashSet<String> = self.texts()?.into_iter().collect();
        let events: HashSet<String> = self.texts()?.into_iter().collect();
        let event_types = self.str_pairs()?;
        let imxmlobject = self.boolean()?;
        let deprecated = match self.u8()? {
            0 => None,
            1 => Some(DeprecatedInfo {
                since: self.opt_text()?,
                replacement: self.opt_text()?,
                message: self.opt_text()?,
            }),
            _ => return None,
        };
        let class_bindable = self.boolean()?;
        let frame_factory_class = self.opt_text()?;
        Some(ComponentInfo {
            properties,
            methods,
            method_bindable_events,
            style_methods,
            method_return_types,
            class_bindable_events,
            styles,
            style_formats,
            effects,
            excludes,
            default_property,
            ancestors,
            events,
            event_types,
            imxmlobject,
            deprecated,
            class_bindable,
            frame_factory_class,
        })
    }

    pub(crate) fn parse_probes(&mut self) -> Option<Vec<StoredProbe>> {
        let count = self.len()?;
        let mut out = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let qname = self.text()?;
            let code = self.u8()?;
            if code > 2 {
                return None;
            }
            let path = self.opt_text()?;
            let content_hash = match self.u8()? {
                0 => None,
                1 => Some(self.u64()?),
                _ => return None,
            };
            out.push(StoredProbe {
                qname,
                code,
                path,
                content_hash,
            });
        }
        Some(out)
    }

    pub(crate) fn mxml_model(&mut self) -> Option<MxmlModel> {
        let count = self.len()?;
        let mut components = Vec::with_capacity(count.min(1 << 16));
        for _ in 0..count {
            let qname = self.text()?;
            let info = self.component_info()?;
            components.push((qname, info));
        }
        let known_defs = self.texts()?;
        let seeded = self.pairs()?;
        Some((components, known_defs, seeded))
    }
}
