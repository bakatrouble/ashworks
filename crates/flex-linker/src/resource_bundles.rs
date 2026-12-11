//! `[ResourceBundle]` report edges (`flex2.compiler.as3.SyntaxTreeEvaluator`
//! + `CompilerAPI.checkResourceBundles` + `CULinkable`).
//!
//! Java map: a class carrying `[ResourceBundle("core")]` metadata records the
//! bundle name in `unit.resourceBundleHistory`; `checkResourceBundles`
//! resolves each name per locale to the compiled `en_US$core_properties`
//! class and stores it in `unit.resourceBundles`; `CULinkable` unions those
//! into the script's `<dep/>` set. The information lives in the ABC
//! metadata pool — not in `catalog.xml` (verified: the shipped
//! `framework.swc` catalog entry for `mx.core:UIComponent` carries zero
//! `en_US` deps while the reference report shows
//! `en_US$core_properties` + `en_US$skins_properties`, exactly the two
//! `[ResourceBundle]` metadata values on `UIComponent.as`).
//!
//! [`resource_bundle_names`] decodes just the metadata section of a linked
//! script's ABC (via [`abc::AbcFile`]'s section walk — no new parser, no
//! `asc-frontend`/`abc` edits) and returns the `ResourceBundle` values.
//! The caller maps them per locale with [`resource_bundle_id`].
//!
//! Gap (open, not hidden): the compiled `<locale>$<bundle>_properties`
//! classes themselves are emitted by the `I18n` compiler slot from the
//! locale `.properties` files — driver work outside this crate — so the
//! scripts they would define are not linked yet. The edges are recorded
//! anyway (exactly like the reference, which always links both sides);
//! [`is_resource_bundle_id`] marks them so dep pruning keeps them instead
//! of dropping them as orphan edges.

/// Report dep id for one compiled resource-bundle class:
/// `<locale>$<bundle>_properties` (e.g. `en_US$core_properties`).
#[must_use]
pub fn resource_bundle_id(locale: &str, bundle: &str) -> String {
    format!("{locale}${bundle}_properties")
}

/// `true` for compiled resource-bundle class ids
/// (`<locale>$<bundle>_properties`: contains `$`, ends with `_properties`).
#[must_use]
pub fn is_resource_bundle_id(id: &str) -> bool {
    id.contains('$') && id.ends_with("_properties")
}

/// `ResourceBundle` metadata values carried by one ABC image.
///
/// Decodes the file with [`abc::AbcFile`] (constant pool + section
/// boundaries), then parses only the `metadata` section entries
/// (`u30 count`, then per entry `u30 name`, `u30 item-count`,
/// `item-count × (u30 key, u30 value)`): entries named exactly
/// `ResourceBundle` contribute every value string (e.g. `core`, `skins`).
/// Sorted and deduped. Any decode failure yields no names (conservative:
/// fewer dep edges, never a crash on third-party ABCs).
#[must_use]
pub fn resource_bundle_names(abc: &[u8]) -> Vec<String> {
    let Ok(file) = abc::AbcFile::decode(abc) else {
        return Vec::new();
    };
    let Some((_, start, end)) = file
        .sections
        .iter()
        .find(|(name, _, _)| name == "metadata")
        .cloned()
    else {
        return Vec::new();
    };
    let Some(section) = file.tail.get(start..end) else {
        return Vec::new();
    };
    let mut reader = abc::reader::Reader::new(section);
    let mut out = Vec::new();
    // NOTE: `AbcFile.sections` starts each section *after* its `u30` count
    // (`walk_counted` records the start post-count), so entries are parsed
    // to end-of-slice: per entry `u30 name`, `u30 item-count`,
    // `item-count × (u30 key, u30 value)`.
    while reader.remaining() > 0 {
        if parse_metadata_entry(&mut reader, &file.pool, &mut out).is_err() {
            return Vec::new();
        }
        // Bound the walk: a corrupt section must not spin the report build.
        if out.len() > 1024 {
            break;
        }
    }
    out.sort();
    out.dedup();
    out
}

fn parse_metadata_entry(
    reader: &mut abc::reader::Reader<'_>,
    pool: &abc::ConstantPool,
    out: &mut Vec<String>,
) -> Result<(), abc::reader::Error> {
    let name_idx = reader.read_u30()? as usize;
    let item_count = reader.read_u30()?;
    let name = pool.get_string(name_idx).and_then(Result::ok);
    for _ in 0..item_count {
        let key_idx = reader.read_u30()? as usize;
        let value_idx = reader.read_u30()? as usize;
        let _ = key_idx;
        if name == Some("ResourceBundle") {
            if let Some(Ok(bundle)) = pool.get_string(value_idx) {
                out.push(bundle.to_string());
            }
        }
    }
    Ok(())
}
