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
    /// Document root: never an `extra_abcs` / non-root entry.
    Document(DocumentRegistration),
}

impl RegistrationRecord {
    /// Class name bound to either a symbol link or the root.
    #[must_use]
    pub fn class_name(&self) -> &str {
        match self {
            Self::Symbol(s) => &s.class_name,
            Self::Document(d) => &d.class_name,
        }
    }

    /// Character id: allocated for symbols, always 0 for documents.
    #[must_use]
    pub fn char_id(&self) -> u16 {
        match self {
            Self::Symbol(s) => s.char_id,
            Self::Document(d) => d.char_id,
        }
    }

    /// Generated ABC bytes for the `DoAbc2` payload.
    #[must_use]
    pub fn abc(&self) -> &[u8] {
        match self {
            Self::Symbol(s) => &s.abc,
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
            RegistrationRecord::Document(d) => RegistrationRecord::Document(DocumentRegistration {
                class_name: d.class_name.clone(),
                char_id: 0, // root convention: never remapped
                abc: d.abc.clone(),
            }),
        })
        .collect()
}
