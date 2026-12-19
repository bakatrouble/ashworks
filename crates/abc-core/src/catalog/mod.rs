//! Lazy per-`library.swf` class catalog (FLEX-274 item 1 / FLEX-296):
//! base/interfaces, merged members with signatures and
//! getter/setter pairing, member details, class-level and
//! per-trait metadata, package functions and namespace values —
//! built once from decoded [`crate::model::Abc`] payloads and
//! shared by every consumer that used to re-read ABC through its
//! own reader (`flex-compiler-core` resolve tables, `flex-swc`
//! harvest/chains/member data).
//!
//! Two dotted-QName spellings are recorded per class because the
//! historical readers disagreed: `qname`/`base` follow the
//! compiler-core rule (QName/QNameA, namespace-set via first
//! packaged namespace, private namespaces unresolvable) and
//! `qname_swc`/`base_swc` follow the flex-swc chains rule (QName
//! only). Consumers keep projecting the spelling they used before;
//! answers are identical.

mod build;
mod codec;
mod codec_read;
mod member;
mod meta;
mod qname;
mod swc_member;

pub use build::ClassCatalog;
pub use codec::encode_catalog;
pub use codec_read::decode_catalog;

/// Namespace flavor of a member trait (wire-kind derived), mirroring
/// the ASC `ObjectValue` namespace kinds the compiler-core tables
/// expose. Mapping to frontend types happens at that consumer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NsKindFact {
    Public,
    Private,
    Internal,
    Protected,
    StaticProtected,
    Custom,
}

/// One namespace a member trait is defined under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamespaceFact {
    pub kind: NsKindFact,
    pub uri: String,
}

/// Trait shape of a catalogued library member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryMemberKindFact {
    Method,
    Getter,
    Setter,
    Field,
}

/// One declared library member (flex-swc projection input):
/// complementary getter/setter traits merge into the first entry
/// via `also_getter`/`also_setter`; `is_final` unions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogLibraryMember {
    pub kind: LibraryMemberKindFact,
    /// Declared return/slot type base name (`"*"` when untyped).
    pub return_type: String,
    pub namespace_uri: String,
    pub namespace_kind: u8,
    pub is_final: bool,
    pub also_getter: bool,
    pub also_setter: bool,
}

/// One merged member (compiler-core projection input): slot/const
/// types, getter return and setter parameter types, writability,
/// method tagging, and the per-trait metadata flags
/// (`PercentProxy`, `Inspectable`, `Bindable`, …). Getter/setter
/// pairs merge by name exactly as the old harvest did.
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per harvested trait-metadata bit (writable/method/PercentProxy/Bindable)"
)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogMember {
    pub name: String,
    pub type_name: Option<String>,
    pub writable: bool,
    pub is_method: bool,
    pub percent_proxy: bool,
    pub percent_proxy_name: Option<String>,
    pub format: Option<String>,
    pub instance_type: Option<String>,
    pub array_element_type: Option<String>,
    pub bindable: bool,
    pub bindable_events: Vec<(String, bool)>,
    pub is_const: bool,
    pub is_static: bool,
    pub bindable_style: bool,
    pub is_getter: bool,
    pub is_setter: bool,
}

/// Signature detail of one member (compiler-core projection):
/// parameter/value types in printed dotted form (`?` optional,
/// `...` rest, `*` untyped), getter/setter/data shape, and the
/// const-null gate.
#[expect(
    clippy::struct_excessive_bools,
    reason = "ABC trait shape flags are independent (get/set/method/static/const/final/data)"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogMemberDetail {
    pub name: String,
    pub namespaces: Vec<NamespaceFact>,
    pub has_get: bool,
    pub has_set: bool,
    pub has_method: bool,
    pub is_static: bool,
    pub is_const: bool,
    pub is_final: bool,
    pub is_data: bool,
    pub param_types: Vec<String>,
    pub value_type: Option<String>,
    pub init_null: bool,
}

/// Class-level MXML metadata harvested from trait metadata entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogClassMeta {
    pub default_property: Option<String>,
    /// `(style name, declared type, format)` in encounter order.
    pub styles: Vec<(String, Option<String>, Option<String>)>,
    /// `(excluded name, kind)` from `[Exclude]` entries.
    pub excludes: Vec<(String, String)>,
    /// Effect names from `[Effect]` entries.
    pub effects: Vec<String>,
    /// Event names from `[Event]` entries.
    pub events: Vec<String>,
    /// `(event name, type)`; type defaults to `flash.events.Event`.
    pub event_types: Vec<(String, String)>,
    pub imxmlobject: bool,
    /// `[Deprecated]` (since, replacement, message).
    pub deprecated: Option<(Option<String>, Option<String>, Option<String>)>,
    pub bindable: bool,
    pub bindable_events: Vec<(String, bool)>,
    pub frame_factory_class: Option<String>,
}

/// One resolved metadata item: `(key, value)`, `None` where a
/// pool index is 0 or unresolvable.
pub type MetadataItemFact = (Option<String>, Option<String>);

/// One script-trait metadata entry: `(dotted class, metadata
/// name, resolved items)`.
pub type ScriptMetadataEntry = (String, String, Vec<MetadataItemFact>);

/// One catalogued class/interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassInfo {
    /// Compiler-rule dotted QName (`None` = compiler readers skip it).
    pub qname: Option<String>,
    /// Chains-rule dotted QName (`flash.display.Sprite`).
    pub qname_swc: Option<String>,
    /// Direct base, compiler rule.
    pub base: Option<String>,
    /// Direct base, chains rule.
    pub base_swc: Option<String>,
    /// Direct interfaces, compiler rule (unresolvable dropped).
    pub interfaces: Vec<String>,
    /// Direct interfaces, flex-swc candidate expansion (raw
    /// flattened, duplicates kept).
    pub interface_candidates: Vec<String>,
    pub is_interface: bool,
    pub is_final: bool,
    /// `dynamic class` (instance not sealed).
    pub is_dynamic: bool,
    /// Merged members (instance traits then static traits).
    pub members: Vec<CatalogMember>,
    pub member_details: Vec<CatalogMemberDetail>,
    pub meta: CatalogClassMeta,
    /// `[SkinPart]` members: `(part name, required)` in trait order.
    pub skin_parts: Vec<(String, bool)>,
    /// Declared members for the flex-swc member projection,
    /// merged by name in first-insertion order.
    pub library_members: Vec<(String, CatalogLibraryMember)>,
    /// Declared method/getter returns (instance traits):
    /// `(member local name, return base name)`.
    pub member_returns: Vec<(String, String)>,
    /// Declared instance-trait local names (interface projection),
    /// in declaration order, deduped.
    pub interface_members: Vec<String>,
    /// Declared members from instance traits only (split tables).
    pub instance_members: Vec<(String, CatalogLibraryMember)>,
    /// Declared members from class (static) traits only.
    pub static_members: Vec<(String, CatalogLibraryMember)>,
}
