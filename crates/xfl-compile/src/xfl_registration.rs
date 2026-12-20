//! Pure conversion of XFL lowering output into timeline-class
//! registration records (integration spec §3 input shapes).
//!
//! flex-media owns the lowering seam but not SWF registration:
//! `SymbolClass`/`DoAbc2` emission, root-unit flags and id staging
//! belong to compc/payload. This module deliberately uses local
//! plain structs — no `flex-linker` types are imported, preserving
//! the crate dependency direction. The consumer maps these records
//! onto its own tag structs.
//!
//! Semantics:
//! - Symbol records carry a `char_id` that is an allocated
//!   character id from lowering (the `DefineSprite` / button id).
//! - Document records always carry id 0 (root convention) and
//!   must be registered last, never in `extra_abcs`.
//! - Id remapping is expressed as a pure function over the records;
//!   document id 0 is never remapped. Consumers must apply the
//!   same remap to every `DefineSprite` id and its symbol record.

use crate::xfl_scripts::{TimelineClasses, TimelineGenerator};
use crate::xfl_sprite::Lowerer;
use ash_xfl::{DomDocument, SymbolItem};
use swf::Tag;

/// One symbol timeline class to register as `SymbolClassLink`
/// plus `DoAbc2`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolRegistration {
    /// Simple class name (last `/`-component of the symbol name).
    pub class_name: String,
    /// Allocated sprite character id from lowering.
    pub char_id: u16,
    /// Generated ABC bytes.
    pub abc: Vec<u8>,
}

/// One exported linkage class bound to a library character
/// whose ABC lives in the primary merged ABC (the driver
/// compiled the class from `scripts/*.as`): `SymbolClass`
/// binding only, no `DoAbc2` payload of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedRegistration {
    /// Qualified linkage class name (`linkageClassName`).
    pub class_name: String,
    /// Allocated character id (sprite/button/sound/bitmap).
    pub char_id: u16,
}

/// One document main-timeline class to register as the root
/// (SimpleMovie eager root unit plus the last
/// `SymbolClassLink { id: 0 }`; FlexMovie `topLevelClass` id 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRegistration {
    /// Qualified `<pkg>_fla.MainTimeline` class name.
    pub class_name: String,
    /// Always 0 (root convention).
    pub char_id: u16,
    /// Generated ABC bytes.
    pub abc: Vec<u8>,
}

/// A registration record in consumer order: symbols (in lowering
/// / declaration order) followed by the document root record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationRecord {
    /// Symbol timeline: `SymbolClassLink { id: char_id,
    /// class_name }` + `DoAbc2 { name: class_name, data: abc }`.
    Symbol(SymbolRegistration),
    /// Exported linkage class: `SymbolClassLink` only; the
    /// class definition rides the primary merged ABC.
    Linked(LinkedRegistration),
    /// Document root: never an `extra_abcs` / non-root entry.
    Document(DocumentRegistration),
}

impl RegistrationRecord {
    /// Class name bound to either a symbol link or the root.
    #[must_use]
    pub fn class_name(&self) -> &str {
        match self {
            Self::Symbol(s) => &s.class_name,
            Self::Linked(l) => &l.class_name,
            Self::Document(d) => &d.class_name,
        }
    }

    /// Character id: allocated for symbols, always 0 for documents.
    #[must_use]
    pub fn char_id(&self) -> u16 {
        match self {
            Self::Symbol(s) => s.char_id,
            Self::Linked(l) => l.char_id,
            Self::Document(d) => d.char_id,
        }
    }

    /// Generated ABC bytes for the `DoAbc2` payload (empty for
    /// binding-only `Linked` records).
    #[must_use]
    pub fn abc(&self) -> &[u8] {
        match self {
            Self::Symbol(s) => &s.abc,
            Self::Linked(_) => b"",
            Self::Document(d) => &d.abc,
        }
    }
}

/// Convert lowering output into registration records.
///
/// `tags` is the lowered definition/tag stream (consumers use its
/// `DefineSprite` ids for id remap); `classes` is
/// `Lowerer::timeline_classes()` triples `(class_name, char_id, abc)`.
/// Triples with id 0 become [`RegistrationRecord::Document`]
/// (root, last), all others become [`RegistrationRecord::Symbol`]
/// in their recorded order. No tags are emitted or mutated.
#[must_use]
pub fn registration_records(
    tags: &[Tag<'_>],
    classes: &[(String, u16, Vec<u8>)],
) -> Vec<RegistrationRecord> {
    let _ = tags; // tag stream is the remap source, not a record source
    let mut symbols = Vec::new();
    let mut document = None;
    for (class_name, char_id, abc) in classes {
        if *char_id == 0 {
            document = Some(RegistrationRecord::Document(DocumentRegistration {
                class_name: class_name.clone(),
                char_id: 0,
                abc: abc.clone(),
            }));
        } else {
            symbols.push(RegistrationRecord::Symbol(SymbolRegistration {
                class_name: class_name.clone(),
                char_id: *char_id,
                abc: abc.clone(),
            }));
        }
    }
    symbols.extend(document);
    symbols
}

/// Character ids of `DefineSprite` definitions in a lowered tag
/// stream. Consumers must apply any id remap to these ids *and*
/// the matching symbol record ids identically; document id 0 is
/// absent by construction.
#[must_use]
pub fn defined_sprite_ids(tags: &[Tag<'_>]) -> Vec<u16> {
    tags.iter()
        .filter_map(|tag| match tag {
            Tag::DefineSprite(sprite) => Some(sprite.id),
            _ => None,
        })
        .collect()
}

/// Machine-readable reason a scripted timeline was gated during
/// lowering. Additive surface: the generator closure still returns
/// `Option<Vec<u8>>`; these reasons are recorded alongside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationGate {
    /// No generator was injected (identity `Symbol:<name>` or
    /// `Document:<pkg>_fla`).
    NoGenerator { identity: String },
    /// Scripted document has no known `<pkg>_fla` package name.
    NoDocumentPackage,
    /// Tween pre-scan gate (retired: scripted+tweened
    /// timelines now lower through the generator seam;
    /// retained for report compatibility).
    Tweened { identity: String },
    /// Main timeline is missing (documents only).
    NoTimeline,
    /// The injected generator declined (returned `None`).
    GeneratorDeclined { identity: String },
}

/// Registration records plus gate reasons from one lowering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationReport {
    pub records: Vec<RegistrationRecord>,
    pub gates: Vec<RegistrationGate>,
}

/// Additive report helper: pair [`registration_records`] with the
/// gate reasons recorded during lowering.
#[must_use]
pub fn registration_report(
    tags: &[Tag<'_>],
    classes: &[(String, u16, Vec<u8>)],
    gates: &[RegistrationGate],
) -> RegistrationReport {
    RegistrationReport {
        records: registration_records(tags, classes),
        gates: gates.to_vec(),
    }
}

/// Like `lower_document_with_package_and_generator`, but also
/// returns the machine-readable gate reasons even when lowering
/// itself gates (the regular entry point is unchanged).
#[must_use]
pub fn lower_document_with_package_and_generator_report<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a ash_xfl::XflPackage,
    generator: TimelineGenerator<'a>,
) -> (
    Option<(Vec<swf::Tag<'a>>, TimelineClasses)>,
    Vec<RegistrationGate>,
) {
    let resolver: crate::xfl_sprite::FileResolver<'a> =
        Box::new(move |name: &str| package.read(name).ok());
    let mut lowerer = Lowerer::new_with_resolver(symbols, Some(resolver))
        .with_timeline_generator(generator)
        .with_document_package(package.document_package_name().to_string());
    let result = lowerer
        .document_tags(document)
        .map(|tags| (tags, lowerer.timeline_classes().to_vec()));
    (result, lowerer.registration_gates().to_vec())
}

/// Apply a character-id remap to registration records.
///
/// Symbol ids are replaced by `remap(old_id)`; the document root
/// id 0 is left untouched. Consumers must apply the same remap to
/// `defined_sprite_ids` in the tag stream so `DefineSprite` ids and
/// symbol `SymbolClassLink` ids stay identical.
#[must_use]
pub fn remap_registration_records<F: Fn(u16) -> u16>(
    records: &[RegistrationRecord],
    remap: F,
) -> Vec<RegistrationRecord> {
    records
        .iter()
        .map(|record| match record {
            RegistrationRecord::Symbol(s) => RegistrationRecord::Symbol(SymbolRegistration {
                class_name: s.class_name.clone(),
                char_id: remap(s.char_id),
                abc: s.abc.clone(),
            }),
            RegistrationRecord::Linked(l) => RegistrationRecord::Linked(LinkedRegistration {
                class_name: l.class_name.clone(),
                char_id: remap(l.char_id),
            }),
            RegistrationRecord::Document(d) => RegistrationRecord::Document(DocumentRegistration {
                class_name: d.class_name.clone(),
                char_id: 0, // root convention: never remapped
                abc: d.abc.clone(),
            }),
        })
        .collect()
}

/// Exported linkage class name from raw `linkage*` attributes:
/// `linkageClassName` when set non-empty and export for AS is
/// not authored false (absent means exported, the Animate
/// default alongside a class name).
fn linkage_class_of(raw: &ash_xfl::RawAttrs) -> Option<String> {
    let exported = raw
        .get("linkageExportForAS")
        .is_none_or(|v| !v.trim().eq_ignore_ascii_case("false"));
    if !exported {
        return None;
    }
    raw.get("linkageClassName")
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Exported linkage class of a library symbol, if any.
#[must_use]
pub fn symbol_linkage_class(symbol: &SymbolItem) -> Option<String> {
    linkage_class_of(&symbol.linkage_attrs)
}

/// Exported linkage class of a document media item, if any.
#[must_use]
pub fn media_linkage_class(item: &ash_xfl::MediaItem) -> Option<String> {
    linkage_class_of(&item.raw_attrs)
}

/// Binding-only records for recorded linkage bindings
/// (`(class_name, char_id)` from [`Lowerer::linkage_bindings`]).
#[must_use]
pub fn linkage_records(bindings: &[(String, u16)]) -> Vec<RegistrationRecord> {
    bindings
        .iter()
        .map(|(class_name, char_id)| {
            RegistrationRecord::Linked(LinkedRegistration {
                class_name: class_name.clone(),
                char_id: *char_id,
            })
        })
        .collect()
}

impl<'a> Lowerer<'a> {
    /// Record one linkage binding (first wins per class name).
    pub(crate) fn record_linkage_binding(&mut self, class_name: String, char_id: u16) {
        if !self
            .linkage_bindings
            .iter()
            .any(|(seen, _)| seen == &class_name)
        {
            self.linkage_bindings.push((class_name, char_id));
        }
    }

    /// Linkage bindings recorded during lowering, in
    /// force-lower order: (qualified class name, char id).
    #[must_use]
    pub fn linkage_bindings(&self) -> &[(String, u16)] {
        &self.linkage_bindings
    }
}
