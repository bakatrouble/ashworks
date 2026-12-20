//! Catalog -> stored-class projection: the typed
//! member/meta tables the MXML builder and resolve walks consume,
//! projected from the shared `ash_abc_core::catalog::ClassCatalog`
//! (replacing the Ruffle-reader harvest in the former
//! `abc_parse`/`abc_meta`/`abc_sig` modules).

use std::collections::{HashMap, HashSet};

use ash_abc_core::catalog::{
    CatalogClassMeta, CatalogMember, CatalogMemberDetail, ClassCatalog, NsKindFact,
};

/// One ABC member: name, declared type, writability, and whether it is a
/// plain method (methods are known names but never settable properties).
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per harvested trait-metadata bit (writable/method/PercentProxy/Bindable)"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MemberInfo {
    pub name: String,
    pub type_name: Option<String>,
    pub writable: bool,
    pub is_method: bool,
    /// The declaring trait carries `[PercentProxy]`.
    pub percent_proxy: bool,
    /// `[PercentProxy("...")]` positional value.
    pub percent_proxy_name: Option<String>,
    pub format: Option<String>,
    pub instance_type: Option<String>,
    pub array_element_type: Option<String>,
    /// The declaring trait carries `[Bindable]`.
    pub bindable: bool,
    pub bindable_events: Vec<(String, bool)>,
    pub is_const: bool,
    pub is_static: bool,
    pub bindable_style: bool,
    pub is_getter: bool,
    pub is_setter: bool,
}

/// Class-level MXML metadata (catalogue projection).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ClassMeta {
    pub default_property: Option<String>,
    pub styles: Vec<(String, Option<String>, Option<String>)>,
    pub excludes: Vec<(String, String)>,
    pub effects: Vec<String>,
    pub events: Vec<String>,
    pub event_types: Vec<(String, String)>,
    pub imxmlobject: bool,
    pub deprecated: Option<(Option<String>, Option<String>, Option<String>)>,
    pub bindable: bool,
    pub bindable_events: Vec<(String, bool)>,
    pub frame_factory_class: Option<String>,
}

/// One ABC class: typed members plus direct base/interfaces (dotted) and
/// class-level metadata.
#[derive(Debug, Clone, Default)]
pub(crate) struct StoredClass {
    pub members: Vec<MemberInfo>,
    pub base: Option<String>,
    pub interfaces: Vec<String>,
    pub meta: ClassMeta,
    pub member_details: Vec<ash_asc_semantics::typed::MemberDetail>,
    pub is_interface: bool,
    pub is_final: bool,
    pub is_dynamic: bool,
}

fn to_member(m: &CatalogMember) -> MemberInfo {
    MemberInfo {
        name: m.name.clone(),
        type_name: m.type_name.clone(),
        writable: m.writable,
        is_method: m.is_method,
        percent_proxy: m.percent_proxy,
        percent_proxy_name: m.percent_proxy_name.clone(),
        format: m.format.clone(),
        instance_type: m.instance_type.clone(),
        array_element_type: m.array_element_type.clone(),
        bindable: m.bindable,
        bindable_events: m.bindable_events.clone(),
        is_const: m.is_const,
        is_static: m.is_static,
        bindable_style: m.bindable_style,
        is_getter: m.is_getter,
        is_setter: m.is_setter,
    }
}

fn to_meta(m: &CatalogClassMeta) -> ClassMeta {
    ClassMeta {
        default_property: m.default_property.clone(),
        styles: m.styles.clone(),
        excludes: m.excludes.clone(),
        effects: m.effects.clone(),
        events: m.events.clone(),
        event_types: m.event_types.clone(),
        imxmlobject: m.imxmlobject,
        deprecated: m.deprecated.clone(),
        bindable: m.bindable,
        bindable_events: m.bindable_events.clone(),
        frame_factory_class: m.frame_factory_class.clone(),
    }
}

fn to_detail(d: &CatalogMemberDetail) -> ash_asc_semantics::typed::MemberDetail {
    use ash_asc_semantics::typed::{MemberDetail, NamespaceView, NsKind};
    MemberDetail {
        name: d.name.clone(),
        namespaces: d
            .namespaces
            .iter()
            .map(|ns| NamespaceView {
                kind: match ns.kind {
                    NsKindFact::Public => NsKind::Public,
                    NsKindFact::Private => NsKind::Private,
                    NsKindFact::Internal => NsKind::Internal,
                    NsKindFact::Protected => NsKind::Protected,
                    NsKindFact::StaticProtected => NsKind::StaticProtected,
                    NsKindFact::Custom => NsKind::Custom,
                },
                uri: ns.uri.clone(),
            })
            .collect(),
        has_get: d.has_get,
        has_set: d.has_set,
        has_method: d.has_method,
        is_static: d.is_static,
        is_const: d.is_const,
        is_final: d.is_final,
        is_data: d.is_data,
        param_types: d.param_types.clone(),
        value_type: d.value_type.clone(),
        init_null: d.init_null,
        // Catalog details carry no written attribute words (SWC
        // traits); nested-class members do not surface here.
        attr_words: Vec::new(),
        is_class: false,
    }
}

/// Record every catalogued class into `out` (last entry wins per
/// QName, matching the historical `HashMap::insert` harvest).
pub(crate) fn catalog_into(catalog: &ClassCatalog, out: &mut HashMap<String, StoredClass>) {
    for class in catalog.classes() {
        let Some(qname) = &class.qname else {
            continue;
        };
        out.insert(
            qname.clone(),
            StoredClass {
                members: class.members.iter().map(to_member).collect(),
                base: class.base.clone(),
                interfaces: class.interfaces.clone(),
                meta: to_meta(&class.meta),
                member_details: class.member_details.iter().map(to_detail).collect(),
                is_interface: class.is_interface,
                is_final: class.is_final,
                is_dynamic: class.is_dynamic,
            },
        );
    }
}

/// Package-level function QNames of a catalogued library image.
pub(crate) fn package_functions_from_catalog(catalog: &ClassCatalog) -> HashSet<String> {
    catalog.package_functions().clone()
}
