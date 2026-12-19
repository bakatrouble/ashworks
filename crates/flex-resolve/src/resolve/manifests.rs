//! Namespace manifest mappings (`ManifestParser` port).

use std::collections::HashMap;
use std::path::PathBuf;

use super::package_of_namespace_uri;
use crate::{Source, SourcePath};

/// Component id → class map over the `<namespace>` manifest files, mirroring
/// `CompilerAPI.getNameMappings` (`ManifestParser.parse` over each
/// uri → manifest file). Only the stable `<component id class>` attributes
/// are read; `lookupOnly` and friends are ignored (resolution only needs
/// the mapping, not linkage roles).
#[derive(Clone, Debug, Default)]
pub struct NamespaceManifests {
    /// `(namespace-uri, component-id)` → fully-qualified class name.
    map: HashMap<(String, String), String>,
}

impl NamespaceManifests {
    #[must_use]
    pub fn empty() -> Self {
        NamespaceManifests::default()
    }

    /// Load every `(uri, manifest-file)` pair; a missing/unparseable file
    /// is skipped (the CLI warns) so one bad manifest never blocks the rest.
    /// Returns the number of component mappings loaded.
    pub fn load(&mut self, entries: &[(String, PathBuf)]) -> usize {
        let mut count = 0;
        for (uri, file) in entries {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            for (id, class) in parse_manifest_components(&text) {
                self.map.insert((uri.clone(), id), class);
                count += 1;
            }
        }
        count
    }

    /// Stable fingerprint of the whole mapping table (sorted,
    /// FNV-1a via `cache_hash::Hash64`), for caller-built cache-key
    /// material: CSS qualified-type resolution reads this table at
    /// `generate` (`CssAdapter`), so a manifest edit that remaps a
    /// component must miss the cache (slice 3).
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let mut rows: Vec<(&String, &String, &String)> = self
            .map
            .iter()
            .map(|((uri, id), class)| (uri, id, class))
            .collect();
        rows.sort();
        let mut hash = crate::cache_hash::Hash64::new("flex-namespace-manifests-v1");
        hash.count(u64::try_from(rows.len()).unwrap_or(u64::MAX));
        for (uri, id, class) in rows {
            hash.text(uri);
            hash.text(id);
            hash.text(class);
        }
        format!("{:016x}", hash.finish())
    }

    /// Look up `local` under an explicit namespace URI.
    pub fn lookup(&self, uri: &str, local: &str) -> Option<&str> {
        self.map
            .get(&(uri.to_string(), local.to_string()))
            .map(String::as_str)
    }

    /// Java `NameMappings.resolveClassName` (+ `StyleModule`'s
    /// `getQualifiedClassName` `:`→`.` rewrite): manifest hit first;
    /// `"*"` resolves to the local name; a package-form URI ending
    /// `.*` concatenates. Used for CSS qualified type selectors.
    #[must_use]
    pub fn resolve_class_name(&self, uri: &str, local: &str) -> Option<String> {
        if let Some(class) = self.lookup(uri, local) {
            return Some(class.replace(':', "."));
        }
        if uri == "*" {
            return Some(local.to_string());
        }
        uri.strip_suffix(".*")
            .map(|package| format!("{package}.{local}"))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// Scan `<component id="…" class="…">` pairs out of a manifest file.
/// Hand-rolled (attribute order and quoting vary; no new XML crate): finds
/// each `<component` open tag, then reads `id`/`class` quoted values inside
/// it. Entries missing either attribute are skipped.
fn parse_manifest_components(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<component") {
        let after = &rest[at + "<component".len()..];
        // The tag name prefix also matches `<componentPackage…`; only a
        // boundary char (whitespace, `/`, `>`) starts a real entry.
        if !after
            .chars()
            .next()
            .is_some_and(|c| c.is_whitespace() || c == '/' || c == '>')
        {
            rest = after;
            continue;
        }
        let end = after.find('>').unwrap_or(after.len());
        let tag = &after[..end];
        let id = quoted_attr(tag, "id");
        let class = quoted_attr(tag, "class");
        if let (Some(id), Some(class)) = (id, class) {
            out.push((id, class));
        }
        rest = &after[end.min(after.len())..];
    }
    out
}

/// `name="value"` / `name='value'` inside one open tag, or `None`.
/// Only the exact `name=` spelling is accepted (what manifests emit).
fn quoted_attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before_ok = at == 0
            || rest[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        let after_eq = rest[at + name.len()..].strip_prefix('=');
        if !before_ok {
            rest = &rest[at + name.len()..];
            continue;
        }
        let Some(eq) = after_eq else {
            rest = &rest[at + name.len()..];
            continue;
        };
        let value = eq.trim_start();
        let quote = value.chars().next()?;
        if quote != '"' && quote != '\'' {
            rest = &rest[at + name.len() + 1..];
            continue;
        }
        let inner = &value[1..];
        let end = inner.find(quote)?;
        return Some(inner[..end].to_string());
    }
    None
}

/// Map one MXML component use (`prefix:local` under namespace `uri`) to its
/// ActionScript QName: package-form URIs concatenate the namespace package
/// with the local name; otherwise the manifest table is consulted.
/// `None` means unresolvable
/// here (the CLI keeps the reference-shaped diagnostic).
pub fn component_qname(uri: &str, local: &str, manifests: &NamespaceManifests) -> Option<String> {
    // Bare `*` namespace = the empty package (`NameMappings.java:89-92`):
    // the local name alone names the class, staged from the source
    // path's parent directory like any same-package sibling.
    if uri == "*" {
        return Some(local.to_string());
    }
    if let Some(package) = package_of_namespace_uri(uri) {
        return Some(format!("{package}.{local}"));
    }
    manifests.lookup(uri, local).map(str::to_string)
}

impl SourcePath {
    /// Resolve one MXML component use to a compilable [`Source`]: map the
    /// (`uri`, `local`) pair through [`component_qname`], then search the
    /// directories exactly like [`SourcePath::resolve_source`].
    #[must_use]
    pub fn resolve_component(
        &self,
        uri: &str,
        local: &str,
        manifests: &NamespaceManifests,
    ) -> Option<Source> {
        let qname = component_qname(uri, local, manifests)?;
        self.resolve_source(&qname)
    }
}
