//! Binary codec for [`ClassCatalog`] (encode side): the on-disk
//! cache form shared across compiler processes (FLEX-314). Layout:
//! magic + schema version, then classes, package functions,
//! namespace values and script metadata, all little-endian with
//! length-prefixed UTF-8 strings. The decode side lives in
//! [`super::codec_read`]; any inconsistency there is a cache miss,
//! never an error.

use super::{
    CatalogClassMeta, CatalogLibraryMember, CatalogMember, CatalogMemberDetail, ClassCatalog,
    ClassInfo, LibraryMemberKindFact, NsKindFact,
};

/// Cache file magic (`FLEX CATalog`).
pub(crate) const MAGIC: &[u8; 4] = b"FCAT";
/// Codec schema version; bump on any layout change (old files miss).
pub(crate) const SCHEMA: u32 = 1;

pub(crate) struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub(crate) fn new() -> Self {
        Writer { buf: Vec::new() }
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub(crate) fn u32t(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub(crate) fn u8b(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub(crate) fn boolean(&mut self, value: bool) {
        self.u8b(u8::from(value));
    }

    pub(crate) fn count(&mut self, len: usize) {
        self.u32t(u32::try_from(len).unwrap_or(u32::MAX));
    }

    pub(crate) fn text(&mut self, value: &str) {
        self.count(value.len());
        self.buf.extend_from_slice(value.as_bytes());
    }

    pub(crate) fn opt_text(&mut self, value: Option<&str>) {
        match value {
            Some(text) => {
                self.boolean(true);
                self.text(text);
            }
            None => self.boolean(false),
        }
    }

    pub(crate) fn text_list(&mut self, values: &[String]) {
        self.count(values.len());
        for value in values {
            self.text(value);
        }
    }

    pub(crate) fn pair_list(&mut self, values: &[(String, String)]) {
        self.count(values.len());
        for (first, second) in values {
            self.text(first);
            self.text(second);
        }
    }
}

/// Encode one catalog to its cache bytes (deterministic except
/// HashSet iteration order, which decode does not observe).
#[must_use]
pub fn encode_catalog(catalog: &ClassCatalog) -> Vec<u8> {
    let mut w = Writer::new();
    w.buf.extend_from_slice(MAGIC);
    w.u32t(SCHEMA);
    encode_classes(&mut w, catalog.classes());
    w.count(catalog.package_functions().len());
    for name in catalog.package_functions() {
        w.text(name);
    }
    w.pair_list(catalog.namespace_values());
    w.count(catalog.script_metadata().len());
    for (class, name, items) in catalog.script_metadata() {
        w.text(class);
        w.text(name);
        w.count(items.len());
        for (key, value) in items {
            w.opt_text(key.as_deref());
            w.opt_text(value.as_deref());
        }
    }
    w.into_bytes()
}

fn encode_classes(w: &mut Writer, classes: &[ClassInfo]) {
    w.count(classes.len());
    for class in classes {
        w.opt_text(class.qname.as_deref());
        w.opt_text(class.qname_swc.as_deref());
        w.opt_text(class.base.as_deref());
        w.opt_text(class.base_swc.as_deref());
        w.text_list(&class.interfaces);
        w.text_list(&class.interface_candidates);
        w.boolean(class.is_interface);
        w.boolean(class.is_final);
        w.boolean(class.is_dynamic);
        w.count(class.members.len());
        for member in &class.members {
            encode_member(w, member);
        }
        w.count(class.member_details.len());
        for detail in &class.member_details {
            encode_detail(w, detail);
        }
        encode_meta(w, &class.meta);
        w.count(class.skin_parts.len());
        for (name, required) in &class.skin_parts {
            w.text(name);
            w.boolean(*required);
        }
        encode_library_members(w, &class.library_members);
        w.pair_list(&class.member_returns);
        w.text_list(&class.interface_members);
        encode_library_members(w, &class.instance_members);
        encode_library_members(w, &class.static_members);
    }
}

fn encode_member(w: &mut Writer, member: &CatalogMember) {
    w.text(&member.name);
    w.opt_text(member.type_name.as_deref());
    w.boolean(member.writable);
    w.boolean(member.is_method);
    w.boolean(member.percent_proxy);
    w.opt_text(member.percent_proxy_name.as_deref());
    w.opt_text(member.format.as_deref());
    w.opt_text(member.instance_type.as_deref());
    w.opt_text(member.array_element_type.as_deref());
    w.boolean(member.bindable);
    w.count(member.bindable_events.len());
    for (name, has_event) in &member.bindable_events {
        w.text(name);
        w.boolean(*has_event);
    }
    w.boolean(member.is_const);
    w.boolean(member.is_static);
    w.boolean(member.bindable_style);
    w.boolean(member.is_getter);
    w.boolean(member.is_setter);
}

fn encode_detail(w: &mut Writer, detail: &CatalogMemberDetail) {
    w.text(&detail.name);
    w.count(detail.namespaces.len());
    for ns in &detail.namespaces {
        w.u8b(ns_kind_byte(ns.kind));
        w.text(&ns.uri);
    }
    w.boolean(detail.has_get);
    w.boolean(detail.has_set);
    w.boolean(detail.has_method);
    w.boolean(detail.is_static);
    w.boolean(detail.is_const);
    w.boolean(detail.is_final);
    w.boolean(detail.is_data);
    w.text_list(&detail.param_types);
    w.opt_text(detail.value_type.as_deref());
    w.boolean(detail.init_null);
}

fn encode_meta(w: &mut Writer, meta: &CatalogClassMeta) {
    w.opt_text(meta.default_property.as_deref());
    w.count(meta.styles.len());
    for (name, ty, format) in &meta.styles {
        w.text(name);
        w.opt_text(ty.as_deref());
        w.opt_text(format.as_deref());
    }
    w.pair_list(&meta.excludes);
    w.text_list(&meta.effects);
    w.text_list(&meta.events);
    w.pair_list(&meta.event_types);
    w.boolean(meta.imxmlobject);
    match &meta.deprecated {
        Some((since, replacement, message)) => {
            w.boolean(true);
            w.opt_text(since.as_deref());
            w.opt_text(replacement.as_deref());
            w.opt_text(message.as_deref());
        }
        None => w.boolean(false),
    }
    w.boolean(meta.bindable);
    w.count(meta.bindable_events.len());
    for (name, has_event) in &meta.bindable_events {
        w.text(name);
        w.boolean(*has_event);
    }
    w.opt_text(meta.frame_factory_class.as_deref());
}

fn encode_library_members(w: &mut Writer, members: &[(String, CatalogLibraryMember)]) {
    w.count(members.len());
    for (name, member) in members {
        w.text(name);
        w.u8b(match member.kind {
            LibraryMemberKindFact::Method => 0,
            LibraryMemberKindFact::Getter => 1,
            LibraryMemberKindFact::Setter => 2,
            LibraryMemberKindFact::Field => 3,
        });
        w.text(&member.return_type);
        w.text(&member.namespace_uri);
        w.u8b(member.namespace_kind);
        w.boolean(member.is_final);
        w.boolean(member.also_getter);
        w.boolean(member.also_setter);
    }
}

fn ns_kind_byte(kind: NsKindFact) -> u8 {
    match kind {
        NsKindFact::Public => 0,
        NsKindFact::Private => 1,
        NsKindFact::Internal => 2,
        NsKindFact::Protected => 3,
        NsKindFact::StaticProtected => 4,
        NsKindFact::Custom => 5,
    }
}
