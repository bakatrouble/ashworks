//! Java `compiler.locale` layer fold: one occurrence list per layer,
//! folded over the lower layers' effective list.
//!
//! Java mechanics being ported (Apache Flex SDK 4.16.1 sources):
//! - `ConfigurationBuffer.storeValue` (`ConfigurationBuffer.java:291-315`
//!   in the SDK tree): a plain (`append=false`) set from a different
//!   source clears the buffered values; same-source sets and `append`
//!   sets accumulate as separate `ConfigurationValue`s in order.
//! - `cfgLocale` (`CompilerConfiguration.java:1249-1252`): each
//!   committed value merges NEW first — `merge(newLocales, locales)` —
//!   unlike the other list setters, which append (`merge(old, new)`,
//!   e.g. `cfgLibraryPath` at `:1198-1201`).
//! - `-locale=` (empty `=` value) never reaches `setVar`:
//!   `CommandLineConfigurator` calls `clearVar` instead
//!   (`CommandLineConfigurator.java:177` in the SDK tree; verified
//!   by `-dump-config` probes). A bare `-locale`
//!   commits one empty value list, with the same net effect.
//!
//! Net rule per layer (probed against reference `mxmlc`/`compc`
//! `-dump-config`, 4.16.1): occurrences before the layer's first plain
//! occurrence retain the lower layers; the first plain occurrence
//! discards the lower layers and any earlier appends; every retained
//! occurrence then prepends in commit order. An occurrence with no
//! values resets the list (the `clearVar`/empty-commit case).

use crate::file::attr_value;
use crate::xml_scan::element_blocks;

/// One `compiler.locale` occurrence within a single layer: one CLI
/// flag occurrence (its comma-split values) or one XML `<locale>`
/// element. `append` is Java's `+=` / `append="true"` marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleOccurrence {
    /// `true` for Java append occurrences (`-locale+=…`,
    /// `<locale append="true">`); they retain lower layers.
    pub append: bool,
    /// Values in written order; empty means the clear/reset case.
    pub values: Vec<String>,
}

impl LocaleOccurrence {
    /// A plain (non-append) occurrence with `values`.
    #[must_use]
    pub fn plain(values: Vec<String>) -> Self {
        Self {
            append: false,
            values,
        }
    }

    /// An append occurrence (`+=` / `append="true"`) with `values`.
    #[must_use]
    pub fn appended(values: Vec<String>) -> Self {
        Self {
            append: true,
            values,
        }
    }
}

/// Fold one layer's occurrences over `current` (the lower layers'
/// effective locale list) following the Java rule documented above.
#[must_use]
pub fn fold_locale_layer(current: &[String], occurrences: &[LocaleOccurrence]) -> Vec<String> {
    let mut result = current.to_vec();
    let mut seen_plain = false;
    for occurrence in occurrences {
        if occurrence.values.is_empty() {
            // `-locale=` / bare / empty element: clear, then restart.
            result.clear();
            seen_plain = true;
        } else if occurrence.append || seen_plain {
            // Retained occurrence: `cfgLocale` merges new first.
            let mut merged = occurrence.values.clone();
            merged.extend(result);
            result = merged;
        } else {
            // First plain occurrence: lower layers and earlier
            // appends in this layer are discarded (buffer clear).
            result.clone_from(&occurrence.values);
            seen_plain = true;
        }
    }
    result
}

/// Build plain occurrences from raw per-occurrence strings (one raw
/// string per flag occurrence, comma-split like
/// [`crate::normalize::split_multi`] but keeping occurrence
/// boundaries). An all-empty raw string yields one empty (reset)
/// occurrence, matching Java `-locale=`.
#[must_use]
pub fn locale_occurrences_from_raw(raw_values: &[String]) -> Vec<LocaleOccurrence> {
    raw_values
        .iter()
        .map(|raw| {
            let values = raw
                .split(',')
                .map(str::trim)
                .filter(|piece| !piece.is_empty())
                .map(ToString::to_string)
                .collect();
            LocaleOccurrence::plain(values)
        })
        .collect()
}

/// Every `<locale>` occurrence in document order (repeated elements
/// and `append="true"` included), for the Java locale fold in
/// `locale_layer`. Scanned with [`element_blocks`] (like
/// `scan_keep_as3_names`) over comment-stripped text so commented
/// usage examples in dumped configs do
/// not count; the serde model in `file.rs` deliberately does not
/// model `<locale>` (repeated elements are duplicate-field errors there —
/// the reference accumulates them). Values are the trimmed
/// `<locale-element>` texts; a bare-text element yields one value.
#[must_use]
pub(crate) fn scan_locale_occurrences(xml: &str) -> Vec<LocaleOccurrence> {
    let stripped = strip_xml_comments(xml);
    let mut occurrences = Vec::new();
    for block in element_blocks(&stripped, "locale") {
        let append =
            attr_value(&block.attrs, "append").is_some_and(|v| v.eq_ignore_ascii_case("true"));
        if block.empty {
            occurrences.push(LocaleOccurrence {
                append,
                values: Vec::new(),
            });
            continue;
        }
        occurrences.push(LocaleOccurrence {
            append,
            values: locale_element_values(&stripped[block.body]),
        });
    }
    occurrences
}

/// `<locale-element>` texts in `inner`, in order; bare text (no
/// child elements) yields one trimmed value, matching the former
/// serde `ListXml` fallback.
fn locale_element_values(inner: &str) -> Vec<String> {
    let mut values = Vec::new();
    for block in element_blocks(inner, "locale-element") {
        if block.empty {
            continue;
        }
        let text = inner[block.body].trim();
        if !text.is_empty() {
            values.push(text.to_string());
        }
    }
    if values.is_empty() && !inner.contains('<') {
        let text = inner.trim();
        if !text.is_empty() {
            values.push(text.to_string());
        }
    }
    values
}

/// Remove `<!-- … -->` spans (an unterminated comment drops the rest).
fn strip_xml_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(open) = rest.find("<!--") {
        out.push_str(&rest[..open]);
        let Some(end) = rest[open + 4..].find("-->") else {
            return out;
        };
        rest = &rest[open + 4 + end + 3..];
    }
    out.push_str(rest);
    out
}
