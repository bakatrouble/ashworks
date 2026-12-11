//! `catalog.xml` reader — port of
//! `flex2.compiler.swc.catalog.CatalogReader` (+ schema from `CatalogWriter`).
//!
//! Covered schema (namespace `http://www.adobe.com/flash/swccatalog/9`
//! is accepted but ignored):
//! ```text
//! <swc>
//!   <versions><swc version/><flex version build minimumSupportedVersion/></versions>
//!   <features><feature-debug/>…</features>
//!   <components><component className name? uri? icon? docs? preview?/></components>
//!   <libraries><library path>
//!     <script name mod signatureChecksum?><def id/><dep id type?/>…</script>
//!     <ext>…</ext>
//!     <keep-as3-metadata><metadata name/>…</keep-as3-metadata>
//!     <digests><digest type signed value/>…</digests>
//!   </library></libraries>
//!   <files><file path mod/></files>
//!   <digests>…</digests>   (lib 1.1 legacy position)
//! </swc>
//! ```

mod reader;

pub use reader::parse_catalog_xml;

use std::collections::HashMap;

use crate::types::{Digest, SwcCatalog, SwcLibrary};

/// Catalog parse failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    Xml(String),
    MissingAttr {
        element: String,
        attr: String,
    },
    BadInt {
        element: String,
        attr: String,
        value: String,
    },
    /// Unknown `<feature-*>` carrying `required="true"`.
    /// Mirrors `SwcException.UnsupportedFeature`, thrown by Java's
    /// `FeatureReader` for exactly this case.
    UnsupportedFeature(String),
    /// Unknown element inside the `<libraries>` section.
    /// Mirrors `SwcException.UnknownElementInCatalog(element, "libraries")`,
    /// thrown by `CatalogReader.handleUnknownRecord` (tolerated only for
    /// SWCs newer than the compiler's library version).
    UnknownElement {
        element: String,
        section: String,
    },
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Reference-shaped messages (`SwcException_en.properties`):
        // `NoElementValue= no value was found for required element ${name}.`,
        // `UnknownElementInCatalog= unknown element ${element} found in
        // ${section} section in catalog.xml.` SAX faults pass through raw.
        match self {
            CatalogError::Xml(e) => write!(f, "{e}"),
            CatalogError::MissingAttr { attr, .. } => {
                write!(f, "no value was found for required element {attr}.")
            }
            CatalogError::BadInt {
                element,
                attr,
                value,
            } => write!(f, "catalog <{element}> @{attr} not an int: {value}"),
            CatalogError::UnsupportedFeature(name) => {
                write!(f, "catalog requires unsupported feature <{name}>")
            }
            CatalogError::UnknownElement { element, section } => write!(
                f,
                "unknown element {element} found in {section} section in catalog.xml."
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

fn local_name(raw: &str) -> String {
    raw.rsplit(':').next().unwrap_or("").to_string()
}

fn attrs(
    e: &quick_xml::events::BytesStart,
    _element: &str,
) -> Result<HashMap<String, String>, CatalogError> {
    let mut map = HashMap::new();
    for a in e.attributes() {
        let a = a.map_err(|e| CatalogError::Xml(e.to_string()))?;
        let key = a.key.as_ref().to_owned();
        let raw = a.value.into_owned();
        let val = quick_xml::escape::unescape(&raw)
            .map_err(|e| CatalogError::Xml(e.to_string()))?
            .into_owned();
        map.insert(key, val);
    }
    Ok(map)
}

fn required(
    map: &HashMap<String, String>,
    element: &str,
    attr: &str,
) -> Result<String, CatalogError> {
    map.get(attr)
        .cloned()
        .ok_or_else(|| CatalogError::MissingAttr {
            element: element.to_string(),
            attr: attr.to_string(),
        })
}

fn parse_i64(
    map: &HashMap<String, String>,
    element: &str,
    attr: &str,
    required_attr: bool,
) -> Result<Option<i64>, CatalogError> {
    match map.get(attr) {
        None if !required_attr => Ok(None),
        None => Err(CatalogError::MissingAttr {
            element: element.to_string(),
            attr: attr.to_string(),
        }),
        Some(v) => v
            .parse::<i64>()
            .map(Some)
            .map_err(|_| CatalogError::BadInt {
                element: element.to_string(),
                attr: attr.to_string(),
                value: v.clone(),
            }),
    }
}

/// Compare `major.minor` version strings numerically (`"1.10" > "1.2"`).
/// Missing parts count as zero; non-numeric parts compare as zero.
/// Mirrors `VersionInfo.compareVersions`.
#[must_use]
pub fn compare_lib_versions(left: &str, right: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return Ordering::Equal,
            (left_part, right_part) => {
                let left_num: i64 = match left_part {
                    Some(text) => text.parse().unwrap_or(0),
                    None => 0,
                };
                let right_num: i64 = match right_part {
                    Some(text) => text.parse().unwrap_or(0),
                    None => 0,
                };
                let order = left_num.cmp(&right_num);
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// `true` when the catalog's `<swc version>` predates `wanted`
/// (e.g. `"1.0" < "1.2"`).
#[must_use]
pub fn lib_version_older_than(catalog: &SwcCatalog, wanted: &str) -> bool {
    match catalog.versions.lib_version.as_deref() {
        Some(v) => compare_lib_versions(v, wanted) == std::cmp::Ordering::Less,
        None => false,
    }
}

/// Compiler library version for SWC-version gating (`VersionInfo`:
/// `LIB_MAJOR_VERSION.LIB_MINOR_VERSION`, currently 1.2).
pub const COMPILER_LIB_VERSION: &str = "1.2";

/// `true` when `swc_version` is newer than the compiler's library version,
/// comparing major versions only (mirrors
/// `VersionInfo.IsNewerLibVersion(v, true)`: `floor(parse(v)) >
/// floor(parse("1.2"))`, unparseable versions compare as 0.0).
#[must_use]
pub fn is_newer_lib_version(swc_version: Option<&str>) -> bool {
    fn floor_major(text: &str) -> f64 {
        text.parse::<f64>().unwrap_or(0.0).floor()
    }
    floor_major(swc_version.unwrap_or("")) > floor_major(COMPILER_LIB_VERSION)
}

/// Post-parse fixups mirroring `CatalogReader` end-element handling:
/// * swc 1.0: fold every `<def id>` to colon form (`NameFormatter.toColon`),
///   because Flash-authored 1.0 SWCs list each definition twice (once
///   colon-form, once dot-form) and `defs` is a set.
/// * swc < 1.2: backfill the "big 5" default AS3 metadata
///   (`StandardDefs.DefaultAS3Metadata`) into every library.
pub fn apply_version_backfills(catalog: &mut SwcCatalog) {
    use std::cmp::Ordering;
    let version = catalog.versions.lib_version.clone().unwrap_or_default();
    if version == "1.0" || compare_lib_versions(&version, "1.0") == Ordering::Equal {
        for lib in catalog.libraries.values_mut() {
            for script in &mut lib.scripts {
                for def in &mut script.defs {
                    *def = crate::names::to_colon(def);
                }
                script.defs.sort();
                script.defs.dedup();
            }
        }
    }
    if compare_lib_versions(&version, "1.2") == Ordering::Less {
        for lib in catalog.libraries.values_mut() {
            for name in crate::types::DEFAULT_AS3_METADATA {
                if !lib.metadata.iter().any(|m| m == name) {
                    lib.metadata.push(name.to_string());
                }
            }
        }
    }
}

fn push_digest(catalog: &mut SwcCatalog, current_library: Option<&str>, digest: Digest) {
    if let Some(path) = current_library {
        if let Some(lib) = catalog.libraries.get_mut(path) {
            lib.digests.push(digest);
        }
    }
}

fn push_metadata(catalog: &mut SwcCatalog, current_library: Option<&str>, name: String) {
    if let Some(path) = current_library {
        if let Some(lib) = catalog.libraries.get_mut(path) {
            lib.metadata.push(name);
        }
    }
}

fn push_ext(catalog: &mut SwcCatalog, current_library: Option<&str>, text: &str) {
    if let Some(path) = current_library {
        if let Some(lib) = catalog.libraries.get_mut(path) {
            lib.externs.push(text.to_string());
        }
    }
}

fn ensure_library(catalog: &mut SwcCatalog, path: &str) {
    catalog
        .libraries
        .entry(path.to_string())
        .or_insert_with(|| SwcLibrary {
            path: path.to_string(),
            ..Default::default()
        });
}

/// Parse one `catalog.xml` document, rejecting unknown `<feature-*>`
/// elements that carry `required="true"`.
///
/// This is the Java-faithful entry point: `CatalogReader.FeatureReader`
/// throws `SwcException.UnsupportedFeature` for exactly this case, while
/// optional unknown features are ignored. The lenient
/// [`parse_catalog_xml`] instead records them in
/// [`SwcCatalog::unknown_features`](crate::types::SwcCatalog::unknown_features).
pub fn parse_catalog_xml_strict(xml: &str) -> Result<SwcCatalog, CatalogError> {
    let catalog = parse_catalog_xml(xml)?;
    if let Some(feat) = catalog.unknown_features.iter().find(|f| f.required) {
        return Err(CatalogError::UnsupportedFeature(feat.name.clone()));
    }
    Ok(catalog)
}
