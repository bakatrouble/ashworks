//! Cache hashing: the stable FNV-1a hasher and the unit
//! fingerprints (signature, pre-`generate` state, symbols) the
//! persistent cache keys are built from; see `cache_store`.

use std::collections::HashSet;

use flex_mxml::r#gen::{ComponentInfo, PropertyInfo};

use crate::{CompilationUnit, SymbolTable};

/// Stable FNV-1a 64-bit hasher (the std hasher is keyed per process,
/// so it cannot fingerprint across runs).
#[derive(Debug, Clone)]
pub(crate) struct Hash64 {
    state: u64,
}

impl Hash64 {
    pub(crate) fn new(domain: &str) -> Self {
        let mut hash = Hash64 {
            state: 0xcbf2_9ce4_8422_2325,
        };
        hash.feed(domain.as_bytes());
        hash
    }

    pub(crate) fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// Length-framed feed: field boundaries can never alias.
    pub(crate) fn framed(&mut self, bytes: &[u8]) {
        self.feed(&u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_le_bytes());
        self.feed(bytes);
    }

    pub(crate) fn text(&mut self, value: &str) {
        self.framed(value.as_bytes());
    }

    pub(crate) fn opt_text(&mut self, value: Option<&String>) {
        match value {
            Some(text) => {
                self.feed(&[1]);
                self.text(text);
            }
            None => self.feed(&[0]),
        }
    }

    pub(crate) fn boolean(&mut self, value: bool) {
        self.feed(&[u8::from(value)]);
    }

    pub(crate) fn count(&mut self, value: u64) {
        self.feed(&value.to_le_bytes());
    }

    pub(crate) fn texts<'a>(&mut self, values: impl Iterator<Item = &'a str>) {
        let mut sorted: Vec<&str> = values.collect();
        sorted.sort_unstable();
        self.count(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
        for value in sorted {
            self.text(value);
        }
    }

    #[must_use]
    pub(crate) fn finish(self) -> u64 {
        self.state
    }
}

fn census_hash(hash: &mut Hash64, unit: &CompilationUnit) {
    hash.count(u64::try_from(unit.class_census.len()).unwrap_or(u64::MAX));
    for row in &unit.class_census {
        hash.text(&row.dotted);
        hash.boolean(row.dynamic);
        hash.opt_text(row.base.as_ref());
        hash.boolean(row.interface);
        hash.texts(row.iface_bases.iter().map(String::as_str));
        hash.texts(row.members.iter().map(String::as_str));
    }
}

/// Public-signature fingerprint of a unit: definitions, defined
/// classes, the class census (names, dynamics, bases, members) and
/// implemented interfaces — everything a dependent's `generate` can
/// observe about this unit, and nothing about its bodies. Mirrors the
/// reference signature CRC (`CompilerAPI.computeSignatureChecksum`,
/// `CompilerAPI.java:2608`, gated at `:2035-2061`).
pub(crate) fn signature_hash(unit: &CompilationUnit) -> u64 {
    let mut hash = Hash64::new("flex-unit-signature-v1");
    hash.texts(unit.definitions.iter().map(String::as_str));
    hash.count(u64::try_from(unit.defined_classes.len()).unwrap_or(u64::MAX));
    for (package, short) in &unit.defined_classes {
        hash.text(package);
        hash.text(short);
    }
    census_hash(&mut hash, unit);
    hash.texts(unit.implements_interfaces.iter().map(String::as_str));
    hash.finish()
}

fn external_hash(hash: &mut Hash64, unit: &CompilationUnit) {
    let ext = &unit.external_classes;
    hash.texts(ext.dynamic.iter().map(String::as_str));
    hash.texts(ext.interfaces.iter().map(String::as_str));
    let mut member_rows: Vec<(&String, &HashSet<String>)> = ext.members.iter().collect();
    member_rows.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(member_rows.len()).unwrap_or(u64::MAX));
    for (name, members) in member_rows {
        hash.text(name);
        hash.texts(members.iter().map(String::as_str));
    }
    let mut base_rows: Vec<(&String, &Option<String>)> = ext.bases.iter().collect();
    base_rows.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(base_rows.len()).unwrap_or(u64::MAX));
    for (name, base) in base_rows {
        hash.text(name);
        hash.opt_text(base.as_ref());
    }
    let mut iface_rows: Vec<(&String, &Vec<String>)> = ext.iface_bases.iter().collect();
    iface_rows.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(iface_rows.len()).unwrap_or(u64::MAX));
    for (name, bases) in iface_rows {
        hash.text(name);
        for base in bases {
            hash.text(base);
        }
    }
}

fn resolve_hash(hash: &mut Hash64, unit: &CompilationUnit) {
    let state = &unit.resolve_state;
    let sets = [
        &state.inheritance,
        &state.namespaces,
        &state.types,
        &state.expressions,
    ];
    for set in sets {
        hash.count(u64::try_from(set.len()).unwrap_or(u64::MAX));
        for name in set {
            hash.texts(name.namespaces.iter().map(String::as_str));
            hash.text(&name.local);
        }
    }
    let histories = [
        &state.inheritance_history,
        &state.namespace_history,
        &state.type_history,
        &state.expression_history,
    ];
    for history in histories {
        hash.count(u64::try_from(history.len()).unwrap_or(u64::MAX));
        for (name, qname) in history {
            hash.texts(name.namespaces.iter().map(String::as_str));
            hash.text(&name.local);
            hash.text(qname);
        }
    }
    hash.texts(state.import_packages.iter().map(String::as_str));
    hash.texts(state.import_definitions.iter().map(String::as_str));
}

fn bool_events_hash(hash: &mut Hash64, events: &[(String, bool)]) {
    let mut sorted: Vec<(&str, bool)> = events
        .iter()
        .map(|(name, committing)| (name.as_str(), *committing))
        .collect();
    sorted.sort_unstable();
    hash.count(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
    for (name, committing) in sorted {
        hash.text(name);
        hash.boolean(committing);
    }
}

fn property_hash(hash: &mut Hash64, info: &PropertyInfo) {
    hash.opt_text(info.type_name.as_ref());
    hash.boolean(info.writable);
    hash.boolean(info.percent_proxy);
    hash.opt_text(info.percent_proxy_name.as_ref());
    hash.opt_text(info.format.as_ref());
    hash.opt_text(info.instance_type.as_ref());
    hash.opt_text(info.array_element_type.as_ref());
    hash.boolean(info.bindable);
    bool_events_hash(hash, &info.bindable_events);
    hash.boolean(info.is_const);
    hash.boolean(info.is_static);
    hash.boolean(info.is_getter);
    hash.boolean(info.is_setter);
}

fn opt_string_map_hash(
    hash: &mut Hash64,
    values: &std::collections::HashMap<String, Option<String>>,
) {
    let mut rows: Vec<(&String, &Option<String>)> = values.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(rows.len()).unwrap_or(u64::MAX));
    for (name, value) in rows {
        hash.text(name);
        hash.opt_text(value.as_ref());
    }
}

fn string_map_hash(hash: &mut Hash64, values: &std::collections::HashMap<String, String>) {
    let mut rows: Vec<(&String, &String)> = values.iter().collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(rows.len()).unwrap_or(u64::MAX));
    for (name, value) in rows {
        hash.text(name);
        hash.text(value);
    }
}

/// Sorted hash of one merged component view: every field the MXML
/// lowering reads (properties, methods, styles, effects, excludes,
/// events, bindables, deprecation, frame factory), key-sorted where
/// the storage is a map/set so harvest order cannot alias.
fn component_info_hash(hash: &mut Hash64, info: &ComponentInfo) {
    let mut properties: Vec<(&String, &PropertyInfo)> = info.properties.iter().collect();
    properties.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(properties.len()).unwrap_or(u64::MAX));
    for (name, property) in properties {
        hash.text(name);
        property_hash(hash, property);
    }
    hash.texts(info.methods.iter().map(String::as_str));
    let mut method_events: Vec<(&String, &Vec<(String, bool)>)> =
        info.method_bindable_events.iter().collect();
    method_events.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(method_events.len()).unwrap_or(u64::MAX));
    for (name, events) in method_events {
        hash.text(name);
        bool_events_hash(hash, events);
    }
    hash.texts(info.style_methods.iter().map(String::as_str));
    string_map_hash(hash, &info.method_return_types);
    bool_events_hash(hash, &info.class_bindable_events);
    opt_string_map_hash(hash, &info.styles);
    opt_string_map_hash(hash, &info.style_formats);
    hash.texts(info.effects.iter().map(String::as_str));
    let mut excludes: Vec<(&str, &str)> = info
        .excludes
        .iter()
        .map(|(name, kind)| (name.as_str(), kind.as_str()))
        .collect();
    excludes.sort_unstable();
    hash.count(u64::try_from(excludes.len()).unwrap_or(u64::MAX));
    for (name, kind) in excludes {
        hash.text(name);
        hash.text(kind);
    }
    hash.opt_text(info.default_property.as_ref());
    hash.texts(info.ancestors.iter().map(String::as_str));
    hash.texts(info.events.iter().map(String::as_str));
    string_map_hash(hash, &info.event_types);
    hash.boolean(info.imxmlobject);
    match &info.deprecated {
        Some(deprecated) => {
            hash.feed(&[1]);
            hash.opt_text(deprecated.since.as_ref());
            hash.opt_text(deprecated.replacement.as_ref());
            hash.opt_text(deprecated.message.as_ref());
        }
        None => hash.feed(&[0]),
    }
    hash.boolean(info.class_bindable);
    hash.opt_text(info.frame_factory_class.as_ref());
}

fn components_hash(hash: &mut Hash64, unit: &CompilationUnit) {
    let mut rows: Vec<(&String, &ComponentInfo)> = unit
        .mxml_components
        .iter()
        .map(|(qname, info)| (qname, info))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(rows.len()).unwrap_or(u64::MAX));
    for (qname, info) in rows {
        hash.text(qname);
        component_info_hash(hash, info);
    }
}

/// Fingerprint of everything a `generate` call can observe on the
/// unit itself before it runs: driver-filled fields, census,
/// context attributes, and dependency registrations. Cross-unit
/// inputs enter through `external_classes` and the symbol table
/// (hashed by the caller), so a changed signature changes it.
pub(crate) fn unit_state_hash(unit: &CompilationUnit) -> u64 {
    let mut hash = Hash64::new("flex-unit-state-v1");
    hash.texts(unit.definitions.iter().map(String::as_str));
    hash.texts(unit.placeholders.iter().map(String::as_str));
    hash.count(u64::try_from(unit.dependencies.len()).unwrap_or(u64::MAX));
    for (index, dependency) in unit.dependencies.iter().enumerate() {
        hash.text(dependency);
        // Parallel kinds array; missing entries frame as empty.
        hash.text(unit.dependency_kinds.get(index).map_or("", String::as_str));
    }
    hash.texts(unit.dependency_kinds.iter().map(String::as_str));
    let mut attrs: Vec<(&String, &String)> = unit.context.attributes.iter().collect();
    attrs.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(attrs.len()).unwrap_or(u64::MAX));
    for (key, value) in attrs {
        hash.text(key);
        hash.text(value);
    }
    hash.boolean(unit.context.has_asc_context);
    hash.boolean(unit.interface_first_dep);
    hash.texts(unit.implements_interfaces.iter().map(String::as_str));
    hash.count(u64::try_from(unit.implements_entry_ordinal).unwrap_or(u64::MAX));
    match unit.file_private_ticket {
        Some(ticket) => {
            hash.feed(&[1]);
            hash.count(u64::from(ticket));
        }
        None => hash.feed(&[0]),
    }
    hash.text(&format!("{:?}", unit.generated_kind));
    hash.texts(unit.diagnostics.iter().map(String::as_str));
    hash.texts(unit.mixins.iter().map(String::as_str));
    hash.texts(unit.extra_classes.iter().map(String::as_str));
    hash.texts(unit.resource_bundle_history.iter().map(String::as_str));
    hash.texts(unit.resource_bundles.iter().map(String::as_str));
    hash.texts(unit.mxml_known_defs.iter().map(String::as_str));
    // Component-view contents (slice 2): a view-only SWC/manifest
    // change must still miss the cache.
    components_hash(&mut hash, unit);
    hash.count(u64::try_from(unit.embeds.len()).unwrap_or(u64::MAX));
    for embed in &unit.embeds {
        hash.text(&embed.class_name);
        hash.count(u64::try_from(embed.args.len()).unwrap_or(u64::MAX));
        for (key, value) in &embed.args {
            hash.text(key);
            hash.text(value);
        }
    }
    // Parse1-captured movie assets (slice 3): FXG bitmap images read
    // at parse1 (`bitmap_images`) ride the payload, so their bytes
    // are pre-generate state.
    hash.count(u64::try_from(unit.assets.len()).unwrap_or(u64::MAX));
    for asset in &unit.assets {
        hash.text(&asset.class_name);
        hash.text(&asset.mime);
        hash.framed(&asset.bytes);
        hash.count(u64::try_from(asset.images.len()).unwrap_or(u64::MAX));
        for image in &asset.images {
            hash.text(&image.source);
            hash.framed(&image.bytes);
        }
    }
    census_hash(&mut hash, unit);
    external_hash(&mut hash, unit);
    resolve_hash(&mut hash, unit);
    hash.finish()
}

/// Fingerprint of the global symbol registry a `generate` may consult
/// (definition → source map, MultiName promotions, resource bundles).
pub(crate) fn symbols_hash(symbols: &SymbolTable) -> u64 {
    let mut hash = Hash64::new("flex-symbols-v1");
    let mut defs: Vec<(&String, &String)> = symbols.definitions.iter().collect();
    defs.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(defs.len()).unwrap_or(u64::MAX));
    for (qname, source) in defs {
        hash.text(qname);
        hash.text(source);
    }
    let mut bundles: Vec<(&String, &String)> = symbols.resource_bundle_sources.iter().collect();
    bundles.sort_by(|a, b| a.0.cmp(b.0));
    hash.count(u64::try_from(bundles.len()).unwrap_or(u64::MAX));
    for (name, source) in bundles {
        hash.text(name);
        hash.text(source);
    }
    let mut names: Vec<String> = symbols
        .multi_names
        .iter()
        .map(|(name, qname)| {
            format!(
                "{}\u{1f}{}\u{1f}{qname}",
                name.namespaces.join("\u{1f}"),
                name.local
            )
        })
        .collect();
    names.sort();
    hash.count(u64::try_from(names.len()).unwrap_or(u64::MAX));
    for name in names {
        hash.text(&name);
    }
    hash.finish()
}
