//! Binary codec for [`ClassCatalog`] (decode side): strict
//! bounds-checked reader mirroring [`super::codec`]. Any
//! inconsistency (bad magic/schema, truncated input, implausible
//! counts, trailing bytes) yields `None` — callers treat that as
//! a cache miss and rebuild from the SWC.

use super::codec::{MAGIC, SCHEMA};
use super::{
    CatalogClassMeta, CatalogLibraryMember, CatalogMember, CatalogMemberDetail, ClassCatalog,
    ClassInfo, LibraryMemberKindFact, NamespaceFact, NsKindFact,
};

pub(crate) struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    fn byte(&mut self) -> Option<u8> {
        let value = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }

    fn u32t(&mut self) -> Option<u32> {
        let slice = self.buf.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn boolean(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// Vec length: every encoded element consumes at least one
    /// byte, so a count beyond the remaining input is corrupt.
    /// This also bounds allocations by the input size.
    fn count(&mut self) -> Option<usize> {
        let value = usize::try_from(self.u32t()?).ok()?;
        if value > self.remaining() {
            return None;
        }
        Some(value)
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::try_from(self.u32t()?).ok()?;
        let slice = self.buf.get(self.pos..self.pos + len)?;
        self.pos += len;
        String::from_utf8(slice.to_vec()).ok()
    }

    #[expect(
        clippy::option_option,
        reason = "outer None = corrupt cache entry; inner None = absent field"
    )]
    fn opt_text(&mut self) -> Option<Option<String>> {
        if self.boolean()? {
            Some(Some(self.text()?))
        } else {
            Some(None)
        }
    }

    fn text_list(&mut self) -> Option<Vec<String>> {
        let len = self.count()?;
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.text()?);
        }
        Some(out)
    }

    fn pair_list(&mut self) -> Option<Vec<(String, String)>> {
        let len = self.count()?;
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push((self.text()?, self.text()?));
        }
        Some(out)
    }

    fn is_exhausted(&self) -> bool {
        self.pos == self.buf.len()
    }
}

/// Decode cache bytes written by [`super::codec::encode_catalog`];
/// `None` on any inconsistency.
#[must_use]
pub fn decode_catalog(bytes: &[u8]) -> Option<ClassCatalog> {
    let mut r = Reader::new(bytes);
    if r.buf.get(..4)? != MAGIC {
        return None;
    }
    r.pos = 4;
    if r.u32t()? != SCHEMA {
        return None;
    }
    let classes = decode_classes(&mut r)?;
    let fn_count = r.count()?;
    let mut package_functions = std::collections::HashSet::with_capacity(fn_count);
    for _ in 0..fn_count {
        package_functions.insert(r.text()?);
    }
    let namespace_values = r.pair_list()?;
    let meta_count = r.count()?;
    let mut script_metadata = Vec::with_capacity(meta_count);
    for _ in 0..meta_count {
        let class = r.text()?;
        let name = r.text()?;
        let item_count = r.count()?;
        let mut items = Vec::with_capacity(item_count);
        for _ in 0..item_count {
            items.push((r.opt_text()?, r.opt_text()?));
        }
        script_metadata.push((class, name, items));
    }
    if !r.is_exhausted() {
        return None;
    }
    Some(ClassCatalog::from_parts(
        classes,
        package_functions,
        namespace_values,
        script_metadata,
    ))
}

fn decode_classes(r: &mut Reader<'_>) -> Option<Vec<ClassInfo>> {
    let len = r.count()?;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        out.push(ClassInfo {
            qname: r.opt_text()?,
            qname_swc: r.opt_text()?,
            base: r.opt_text()?,
            base_swc: r.opt_text()?,
            interfaces: r.text_list()?,
            interface_candidates: r.text_list()?,
            is_interface: r.boolean()?,
            is_final: r.boolean()?,
            is_dynamic: r.boolean()?,
            members: decode_members(r)?,
            member_details: decode_details(r)?,
            meta: decode_meta(r)?,
            skin_parts: decode_skin_parts(r)?,
            library_members: decode_library_members(r)?,
            member_returns: r.pair_list()?,
            interface_members: r.text_list()?,
            instance_members: decode_library_members(r)?,
            static_members: decode_library_members(r)?,
        });
    }
    Some(out)
}

fn decode_skin_parts(r: &mut Reader<'_>) -> Option<Vec<(String, bool)>> {
    let len = r.count()?;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        out.push((r.text()?, r.boolean()?));
    }
    Some(out)
}

fn decode_members(r: &mut Reader<'_>) -> Option<Vec<CatalogMember>> {
    let len = r.count()?;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let name = r.text()?;
        let type_name = r.opt_text()?;
        let writable = r.boolean()?;
        let is_method = r.boolean()?;
        let percent_proxy = r.boolean()?;
        let percent_proxy_name = r.opt_text()?;
        let format = r.opt_text()?;
        let instance_type = r.opt_text()?;
        let array_element_type = r.opt_text()?;
        let bindable = r.boolean()?;
        let event_len = r.count()?;
        let mut bindable_events = Vec::with_capacity(event_len);
        for _ in 0..event_len {
            bindable_events.push((r.text()?, r.boolean()?));
        }
        out.push(CatalogMember {
            name,
            type_name,
            writable,
            is_method,
            percent_proxy,
            percent_proxy_name,
            format,
            instance_type,
            array_element_type,
            bindable,
            bindable_events,
            is_const: r.boolean()?,
            is_static: r.boolean()?,
            bindable_style: r.boolean()?,
            is_getter: r.boolean()?,
            is_setter: r.boolean()?,
        });
    }
    Some(out)
}

fn decode_details(r: &mut Reader<'_>) -> Option<Vec<CatalogMemberDetail>> {
    let len = r.count()?;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let name = r.text()?;
        let ns_len = r.count()?;
        let mut namespaces = Vec::with_capacity(ns_len);
        for _ in 0..ns_len {
            let kind = match r.byte()? {
                0 => NsKindFact::Public,
                1 => NsKindFact::Private,
                2 => NsKindFact::Internal,
                3 => NsKindFact::Protected,
                4 => NsKindFact::StaticProtected,
                5 => NsKindFact::Custom,
                _ => return None,
            };
            namespaces.push(NamespaceFact {
                kind,
                uri: r.text()?,
            });
        }
        out.push(CatalogMemberDetail {
            name,
            namespaces,
            has_get: r.boolean()?,
            has_set: r.boolean()?,
            has_method: r.boolean()?,
            is_static: r.boolean()?,
            is_const: r.boolean()?,
            is_final: r.boolean()?,
            is_data: r.boolean()?,
            param_types: r.text_list()?,
            value_type: r.opt_text()?,
            init_null: r.boolean()?,
        });
    }
    Some(out)
}

fn decode_meta(r: &mut Reader<'_>) -> Option<CatalogClassMeta> {
    let default_property = r.opt_text()?;
    let style_len = r.count()?;
    let mut styles = Vec::with_capacity(style_len);
    for _ in 0..style_len {
        styles.push((r.text()?, r.opt_text()?, r.opt_text()?));
    }
    let excludes = r.pair_list()?;
    let effects = r.text_list()?;
    let events = r.text_list()?;
    let event_types = r.pair_list()?;
    let imxmlobject = r.boolean()?;
    let deprecated = if r.boolean()? {
        Some((r.opt_text()?, r.opt_text()?, r.opt_text()?))
    } else {
        None
    };
    let bindable = r.boolean()?;
    let event_len = r.count()?;
    let mut bindable_events = Vec::with_capacity(event_len);
    for _ in 0..event_len {
        bindable_events.push((r.text()?, r.boolean()?));
    }
    Some(CatalogClassMeta {
        default_property,
        styles,
        excludes,
        effects,
        events,
        event_types,
        imxmlobject,
        deprecated,
        bindable,
        bindable_events,
        frame_factory_class: r.opt_text()?,
    })
}

fn decode_library_members(r: &mut Reader<'_>) -> Option<Vec<(String, CatalogLibraryMember)>> {
    let len = r.count()?;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let name = r.text()?;
        let kind = match r.byte()? {
            0 => LibraryMemberKindFact::Method,
            1 => LibraryMemberKindFact::Getter,
            2 => LibraryMemberKindFact::Setter,
            3 => LibraryMemberKindFact::Field,
            _ => return None,
        };
        out.push((
            name,
            CatalogLibraryMember {
                kind,
                return_type: r.text()?,
                namespace_uri: r.text()?,
                namespace_kind: r.byte()?,
                is_final: r.boolean()?,
                also_getter: r.boolean()?,
                also_setter: r.boolean()?,
            },
        ));
    }
    Some(out)
}
