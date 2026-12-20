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
///
/// Reference-shaped messages (`SwcException_en.properties`):
/// `NoElementValue= no value was found for required element ${name}.`,
/// `UnknownElementInCatalog= unknown element ${element} found in
/// ${section} section in catalog.xml.` SAX faults pass through raw.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    #[error("{0}")]
    Xml(String),
    #[error("no value was found for required element {attr}.")]
    MissingAttr { element: String, attr: String },
    #[error("catalog <{element}> @{attr} not an int: {value}")]
    BadInt {
        element: String,
        attr: String,
        value: String,
    },
    /// Unknown `<feature-*>` carrying `required="true"`.
    /// Mirrors `SwcException.UnsupportedFeature`, thrown by Java's
    /// `FeatureReader` for exactly this case.
    #[error("catalog requires unsupported feature <{0}>")]
    UnsupportedFeature(String),
    /// Unknown element inside the `<libraries>` section.
    /// Mirrors `SwcException.UnknownElementInCatalog(element, "libraries")`,
    /// thrown by `CatalogReader.handleUnknownRecord` (tolerated only for
    /// SWCs newer than the compiler's library version).
    #[error("unknown element {element} found in {section} section in catalog.xml.")]
    UnknownElement { element: String, section: String },
}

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

/// Parse like Java `Double.parseDouble` (`VersionInfo.compareVersions`,
/// VersionInfo.java:215,227): surrounding whitespace (chars `<= ' '`)
/// is trimmed, the exact-case specials `NaN`/`Infinity` (optionally
/// signed) and a trailing `f`/`F`/`d`/`D` float suffix are accepted,
/// as are hex floats (`0x1.8p1`). Anything else — including the
/// `inf`/`infinity`/`nan` spellings Rust accepts but Java rejects,
/// empty text, and multi-dot versions such as `"1.2.3"` (VersionInfo.java:208-209:
/// `a.b.c` is not a number) — is a `NumberFormatException` in Java
/// and maps to the initial `0.0` here.
fn parse_java_double(text: &str) -> f64 {
    let trimmed = text.trim_matches(|c: char| c <= ' ');
    match trimmed {
        "NaN" | "+NaN" | "-NaN" => return f64::NAN,
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let lowered = trimmed.trim_start_matches(['+', '-']).to_ascii_lowercase();
    if matches!(lowered.as_str(), "inf" | "infinity" | "nan") {
        return 0.0;
    }
    let stripped = trimmed
        .strip_suffix(['f', 'F', 'd', 'D'])
        .unwrap_or(trimmed);
    if let Some(hex) = parse_java_hex_float(stripped) {
        return hex;
    }
    stripped.parse::<f64>().unwrap_or(0.0)
}

/// Java hex floating-point (`0x1.8p1` = 3.0): optional sign, hex
/// significand with optional fraction, and a mandatory binary
/// exponent `p`. Returns `None` for non-hex input (the caller then
/// falls back to decimal parsing, which rejects it).
fn parse_java_hex_float(text: &str) -> Option<f64> {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let rest = rest
        .strip_prefix("0x")
        .or_else(|| rest.strip_prefix("0X"))?;
    let (mantissa, exponent) = rest.split_once(['p', 'P'])?;
    let exponent: i32 = exponent.parse().ok()?;
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((int_part, frac_part)) => (int_part, frac_part),
        None => (mantissa, ""),
    };
    if (int_part.is_empty() && frac_part.is_empty())
        || !int_part.chars().all(|c| c.is_ascii_hexdigit())
        || !frac_part.chars().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    let mut value = 0.0f64;
    for digit in int_part.chars() {
        value = value * 16.0 + f64::from(digit.to_digit(16)?);
    }
    let mut scale = 1.0 / 16.0;
    for digit in frac_part.chars() {
        value += f64::from(digit.to_digit(16)?) * scale;
        scale /= 16.0;
    }
    Some(sign * value * (2.0f64).powi(exponent))
}

/// Compare two `"major.minor"` version strings exactly as Java
/// `VersionInfo.compareVersions` (VersionInfo.java:206-253): both are
/// parsed as `double` (unparseable compares as `0.0`), optionally
/// floored to the major version when `compare_major_version` holds,
/// then compared numerically. Because the parse is a `double`,
/// `"1.10"` is `1.1` and compares *less* than `"1.2"`. NaN (from a
/// literal `"NaN"` version) falls through Java's `==`/`<` checks to
/// "greater", and so does it here.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "Java compares the parsed doubles exactly (VersionInfo.java:243)"
)]
pub fn compare_versions(
    left: &str,
    right: &str,
    compare_major_version: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut v1 = parse_java_double(left);
    let mut v2 = parse_java_double(right);
    if compare_major_version {
        v1 = v1.floor();
        v2 = v2.floor();
    }
    if v1 == v2 {
        Ordering::Equal
    } else if v1 < v2 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// Compare `major.minor` version strings as Java doubles — the
/// `compareMajor=false` mode of [`compare_versions`], so `"1.10"`
/// (parsed as 1.1) is less than `"1.2"`. This replaces the former
/// dotted-numeric comparison, which disagreed with
/// `VersionInfo.compareVersions` on multi-digit minors.
#[must_use]
pub fn compare_lib_versions(left: &str, right: &str) -> std::cmp::Ordering {
    compare_versions(left, right, false)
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

/// Mirrors `VersionInfo.IsNewerLibVersion(swcLibVersion,
/// compareMajorVersion)` (VersionInfo.java:187-190): `true` when
/// `compareVersions(swc_version, COMPILER_LIB_VERSION,
/// compare_major_version) > 0`. With `compare_major_version` only the
/// floored majors are compared; without it major and minor are
/// compared as doubles (e.g. `"1.3" > "1.2"`, `"1.10"` = 1.1 is not).
/// Java's callers guard the null case (`Swc.java:507`,
/// `CatalogReader.java:144`); `None` is simply not newer here rather
/// than the `NullPointerException` `Double.parseDouble(null)` gives.
#[must_use]
pub fn is_newer_lib_version_with_compare_major(
    swc_version: Option<&str>,
    compare_major_version: bool,
) -> bool {
    let Some(version) = swc_version else {
        return false;
    };
    compare_versions(version, COMPILER_LIB_VERSION, compare_major_version)
        == std::cmp::Ordering::Greater
}

/// `true` when `swc_version`'s major version is newer than the
/// compiler's — the `VersionInfo.IsNewerLibVersion(v, true)` path
/// used for the `Swc.OldVersion` warning (Swc.java:507). For the
/// `CatalogReader` unknown-record tolerance, which passes
/// `compareMajor=false`, use
/// [`is_newer_lib_version_with_compare_major`] with `false`.
#[must_use]
pub fn is_newer_lib_version(swc_version: Option<&str>) -> bool {
    is_newer_lib_version_with_compare_major(swc_version, true)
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
                    *def = flex_ids::QName::parse_any(def).colon().to_string();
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
    if let Some(path) = current_library
        && let Some(lib) = catalog.libraries.get_mut(path)
    {
        lib.digests.push(digest);
    }
}

fn push_metadata(catalog: &mut SwcCatalog, current_library: Option<&str>, name: String) {
    if let Some(path) = current_library
        && let Some(lib) = catalog.libraries.get_mut(path)
    {
        lib.metadata.push(name);
    }
}

fn push_ext(catalog: &mut SwcCatalog, current_library: Option<&str>, text: &str) {
    if let Some(path) = current_library
        && let Some(lib) = catalog.libraries.get_mut(path)
    {
        lib.externs.push(text.to_string());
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
