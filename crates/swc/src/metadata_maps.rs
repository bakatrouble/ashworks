//! Class-level metadata maps harvested from compiled SWC
//! libraries: script-trait metadata values and presence by
//! dotted class name. Since these project from the
//! shared [`ash_abc_core::catalog::ClassCatalog`] script-metadata
//! record (one decompress/parse/decode per image).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::chains::ChainsError;
use super::harvest::{catalog_from_swc, class_catalog_from_library_swf};

/// Resolved `(key, value)` pairs of one metadata entry (`None` where a
/// pool index is 0 or unresolvable).
pub(crate) type MetadataItems = [(Option<String>, Option<String>)];

fn item_value(items: &MetadataItems, key: Option<&str>) -> Option<String> {
    match key {
        Some(want) => items
            .iter()
            .find(|(item_key, _)| item_key.as_deref() == Some(want))
            .and_then(|(_, item_value)| item_value.clone()),
        None => items
            .iter()
            .find(|(item_key, _)| item_key.as_ref().is_none_or(String::is_empty))
            .and_then(|(_, item_value)| item_value.clone()),
    }
}

/// Class-level metadata values from one `library.swf` image: dotted class
/// → metadata item value, for traits carrying `metadata_name` on their
/// script trait. `key` selects a named item (`implementation="…"`); `None`
/// takes the first positional (unnamed) item. First entry wins.
#[must_use]
pub fn class_metadata_map_from_library_swf(
    swf_bytes: &[u8],
    metadata_name: &str,
    key: Option<&str>,
) -> HashMap<String, String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    class_metadata_map_from_catalog(&catalog, metadata_name, key)
}

pub(crate) fn class_metadata_map_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
    metadata_name: &str,
    key: Option<&str>,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for (class, name, items) in catalog.script_metadata() {
        if name != metadata_name {
            continue;
        }
        if let Some(value) = item_value(items, key) {
            map.entry(class.clone()).or_insert(value);
        }
    }
    map
}

/// Dotted classes carrying a `metadata_name` entry on their script trait
/// in one `library.swf` image (presence only, item values ignored) —
/// the reader for bare metadata such as `[Mixin]`, which the value map
/// cannot see. Undecodable payloads yield an empty set, never an error.
#[must_use]
pub fn class_metadata_presence_from_library_swf(
    swf_bytes: &[u8],
    metadata_name: &str,
) -> HashSet<String> {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    class_metadata_presence_from_catalog(&catalog, metadata_name)
}

pub(crate) fn class_metadata_presence_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
    metadata_name: &str,
) -> HashSet<String> {
    let mut classes = HashSet::new();
    for (class, name, _) in catalog.script_metadata() {
        if name == metadata_name {
            classes.insert(class.clone());
        }
    }
    classes
}

/// Dotted classes carrying `[Mixin]` metadata in one `library.swf`
/// image (see [`class_metadata_presence_from_library_swf`]).
#[must_use]
pub fn mixin_classes_from_library_swf(swf_bytes: &[u8]) -> HashSet<String> {
    class_metadata_presence_from_library_swf(swf_bytes, "Mixin")
}

/// All prelink-relevant class-metadata maps of one `library.swf`
/// image, extracted from one catalog build. Each map carries
/// exactly the values the individual readers
/// ([`class_metadata_presence_from_library_swf`],
/// `AccessibilityClass`/`RemoteClass` maps, `ResourceBundle`
/// positional map) produce for that image — first entry wins.
#[derive(Debug, Default, Clone)]
pub struct SwcClassMetadata {
    /// Dotted classes carrying bare `[Mixin]` metadata.
    pub mixins: HashSet<String>,
    /// `[AccessibilityClass(implementation="…")]` values.
    pub accessibility: HashMap<String, String>,
    /// `[ResourceBundle("…")]` positional values.
    pub resource_bundles: HashMap<String, String>,
    /// `[RemoteClass(alias="…")]` values.
    pub remote_classes: HashMap<String, String>,
}

/// Single-pass extraction of the four prelink metadata maps from one
/// `library.swf` payload (see [`SwcClassMetadata`]).
#[must_use]
pub fn class_metadata_all_from_library_swf(swf_bytes: &[u8]) -> SwcClassMetadata {
    let catalog = class_catalog_from_library_swf(swf_bytes);
    class_metadata_all_from_catalog(&catalog)
}

pub(crate) fn class_metadata_all_from_catalog(
    catalog: &ash_abc_core::catalog::ClassCatalog,
) -> SwcClassMetadata {
    let mut out = SwcClassMetadata::default();
    for (class, name, items) in catalog.script_metadata() {
        match name.as_str() {
            "Mixin" => {
                out.mixins.insert(class.clone());
            }
            "AccessibilityClass" => {
                if let Some(value) = item_value(items, Some("implementation")) {
                    out.accessibility.entry(class.clone()).or_insert(value);
                }
            }
            "ResourceBundle" => {
                if let Some(value) = item_value(items, None) {
                    out.resource_bundles.entry(class.clone()).or_insert(value);
                }
            }
            "RemoteClass" => {
                if let Some(value) = item_value(items, Some("alias")) {
                    out.remote_classes.entry(class.clone()).or_insert(value);
                }
            }
            _ => {}
        }
    }
    out
}

/// [`class_metadata_all_from_library_swf`] over a `.swc` path (one
/// archive open + one `library.swf` parse).
pub fn class_metadata_all_from_swc(path: &Path) -> Result<SwcClassMetadata, ChainsError> {
    Ok(class_metadata_all_from_catalog(&*catalog_from_swc(path)?))
}

/// [`class_metadata_map_from_library_swf`] over a `.swc` file path.
pub fn class_metadata_map_from_swc(
    path: &Path,
    metadata_name: &str,
    key: Option<&str>,
) -> Result<HashMap<String, String>, ChainsError> {
    Ok(class_metadata_map_from_catalog(
        &*catalog_from_swc(path)?,
        metadata_name,
        key,
    ))
}

/// [`class_metadata_presence_from_library_swf`] over a `.swc` path.
pub fn class_metadata_presence_from_swc(
    path: &Path,
    metadata_name: &str,
) -> Result<HashSet<String>, ChainsError> {
    Ok(class_metadata_presence_from_catalog(
        &*catalog_from_swc(path)?,
        metadata_name,
    ))
}

/// Dotted classes carrying `[Mixin]` metadata in one `.swc` (see
/// [`class_metadata_presence_from_swc`]).
pub fn mixin_classes_from_swc(path: &Path) -> Result<HashSet<String>, ChainsError> {
    class_metadata_presence_from_swc(path, "Mixin")
}

/// `[AccessibilityClass(implementation="…")]` values by dotted class.
#[must_use]
pub fn accessibility_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    class_metadata_map_from_library_swf(swf_bytes, "AccessibilityClass", Some("implementation"))
}

/// `[ResourceBundle("…")]` names by dotted class.
#[must_use]
pub fn resource_bundle_map_from_library_swf(swf_bytes: &[u8]) -> HashMap<String, String> {
    class_metadata_map_from_library_swf(swf_bytes, "ResourceBundle", None)
}
