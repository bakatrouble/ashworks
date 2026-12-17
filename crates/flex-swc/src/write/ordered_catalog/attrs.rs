//! Attribute helpers + digest recorded-order projection for the
//! ordered catalog parse.

use quick_xml::events::BytesStart;

use crate::catalog::CatalogError;
use crate::types::Digest;

pub(super) fn unknown_error(container: &str, current: &str) -> CatalogError {
    CatalogError::UnknownElement {
        element: current.to_string(),
        section: container.to_string(),
    }
}

pub(super) fn local_name(raw: &str) -> String {
    raw.rsplit(':').next().unwrap_or("").to_string()
}

pub(super) fn attr(
    e: &BytesStart,
    _element: &str,
    name: &str,
) -> Result<Option<String>, CatalogError> {
    for a in e.attributes() {
        let a = a.map_err(|err| CatalogError::Xml(err.to_string()))?;
        if a.key.as_ref() == name {
            let raw = a.value.into_owned();
            let val = quick_xml::escape::unescape(&raw)
                .map_err(|err| CatalogError::Xml(err.to_string()))?
                .into_owned();
            return Ok(Some(val));
        }
    }
    Ok(None)
}

pub(super) fn required_attr(
    e: &BytesStart,
    element: &str,
    name: &str,
) -> Result<String, CatalogError> {
    attr(e, element, name)?.ok_or_else(|| CatalogError::MissingAttr {
        element: element.to_string(),
        attr: name.to_string(),
    })
}

/// Java `new Long(str)` (`readAttributeLong`): failure text is the
/// `NumberFormatException` message.
fn parse_java_long(value: &str) -> Result<i64, CatalogError> {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CatalogError::Xml(format!("For input string: \"{value}\"")));
    }
    value
        .parse::<i64>()
        .map_err(|_| CatalogError::Xml(format!("For input string: \"{value}\"")))
}

pub(super) fn required_long(
    e: &BytesStart,
    element: &str,
    name: &str,
) -> Result<i64, CatalogError> {
    parse_java_long(&required_attr(e, element, name)?)
}

pub(super) fn optional_long(
    e: &BytesStart,
    element: &str,
    name: &str,
) -> Result<Option<i64>, CatalogError> {
    match attr(e, element, name)? {
        Some(v) => parse_java_long(&v).map(Some),
        None => Ok(None),
    }
}

pub(super) fn digest_from_attrs(e: &BytesStart) -> Result<Digest, CatalogError> {
    Ok(Digest {
        digest_type: required_attr(e, "digest", "type")?,
        signed: attr(e, "digest", "signed")?.is_some_and(|v| v == "true"),
        value: required_attr(e, "digest", "value")?,
    })
}

/// Deduplicate a digest insertion sequence by
/// `createDigestHashValue` key: first-seen key order, later puts
/// replace the value (last digest per key wins).
#[must_use]
pub fn digests_in_recorded_order(digests: &[Digest]) -> Vec<Digest> {
    let mut keys: Vec<String> = Vec::new();
    for digest in digests {
        let key = digest.hash_key();
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys.iter()
        .filter_map(|key| digests.iter().rev().find(|d| &d.hash_key() == key).cloned())
        .collect()
}
