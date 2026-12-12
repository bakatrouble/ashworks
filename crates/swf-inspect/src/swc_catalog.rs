//! Catalog-to-catalog comparison for SWC diffs: first divergence in
//! versions → features → components → libraries (scripts, externs,
//! metadata, then digests) → files order. Build stamps are volatile
//! and skipped: script/file `mod` times never diverge a diff.

use std::collections::BTreeSet;

use flex_swc::{SwcCatalog, SwcComponent, SwcLibrary};

use crate::swc::ParsedSwc;

fn opt_text(value: Option<&str>) -> String {
    value.unwrap_or("-").to_owned()
}

fn opt_num(value: Option<i64>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

/// First catalog divergence between two parsed SWCs, if any.
#[must_use]
pub fn catalog_divergence(a: &ParsedSwc, b: &ParsedSwc) -> Option<String> {
    match (&a.catalog, &b.catalog) {
        (None, None) => match (&a.catalog_error, &b.catalog_error) {
            (Some(x), Some(y)) if x == y => None,
            (x, y) => Some(format!(
                "catalog_parse a={} b={}",
                x.as_deref().unwrap_or("-"),
                y.as_deref().unwrap_or("-")
            )),
        },
        (Some(_), None) => Some(format!(
            "catalog_parse a=ok b={}",
            b.catalog_error.as_deref().unwrap_or("-")
        )),
        (None, Some(_)) => Some(format!(
            "catalog_parse a={} b=ok",
            a.catalog_error.as_deref().unwrap_or("-")
        )),
        (Some(x), Some(y)) => catalogs_divergence(x, y),
    }
}

fn catalogs_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    versions_divergence(a, b)
        .or_else(|| features_divergence(a, b))
        .or_else(|| components_divergence(a, b))
        .or_else(|| libraries_divergence(a, b))
        .or_else(|| files_divergence(a, b))
        .or_else(|| unknown_features_divergence(a, b))
}

fn versions_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    let checks: [(&str, String, String); 4] = [
        (
            "lib_version",
            opt_text(a.versions.lib_version.as_deref()),
            opt_text(b.versions.lib_version.as_deref()),
        ),
        (
            "flex_version",
            opt_text(a.versions.flex_version.as_deref()),
            opt_text(b.versions.flex_version.as_deref()),
        ),
        (
            "flex_build",
            opt_text(a.versions.flex_build.as_deref()),
            opt_text(b.versions.flex_build.as_deref()),
        ),
        (
            "minimum_version",
            opt_text(a.versions.minimum_version.as_deref()),
            opt_text(b.versions.minimum_version.as_deref()),
        ),
    ];
    checks
        .iter()
        .find(|(_, x, y)| x != y)
        .map(|(field, x, y)| format!("versions.{field} a={x} b={y}"))
}

fn features_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    let checks: [(&str, bool, bool); 5] = [
        ("debug", a.features.debug, b.features.debug),
        (
            "script_deps",
            a.features.script_deps,
            b.features.script_deps,
        ),
        (
            "external_deps",
            a.features.external_deps,
            b.features.external_deps,
        ),
        ("components", a.features.components, b.features.components),
        ("files", a.features.files, b.features.files),
    ];
    checks
        .iter()
        .find(|(_, x, y)| x != y)
        .map(|(field, x, y)| format!("features.{field} a={x} b={y}"))
}

fn union_keys<'a>(a: &'a [String], b: &'a [String]) -> Vec<&'a str> {
    let set: BTreeSet<&str> = a.iter().chain(b.iter()).map(String::as_str).collect();
    set.into_iter().collect()
}

fn components_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    let keys_a: Vec<String> = a.components.keys().cloned().collect();
    let keys_b: Vec<String> = b.components.keys().cloned().collect();
    for key in union_keys(&keys_a, &keys_b) {
        match (a.components.get(key), b.components.get(key)) {
            (Some(_), None) => return Some(format!("components[{key}] missing_in_b")),
            (None, Some(_)) => return Some(format!("components[{key}] missing_in_a")),
            (Some(x), Some(y)) => {
                if let Some(div) = component_divergence(key, x, y) {
                    return Some(div);
                }
            }
            (None, None) => {}
        }
    }
    None
}

fn component_divergence(key: &str, x: &SwcComponent, y: &SwcComponent) -> Option<String> {
    let checks: [(&str, String, String); 6] = [
        ("class_name", x.class_name.clone(), y.class_name.clone()),
        (
            "name",
            opt_text(x.name.as_deref()),
            opt_text(y.name.as_deref()),
        ),
        (
            "uri",
            opt_text(x.uri.as_deref()),
            opt_text(y.uri.as_deref()),
        ),
        (
            "icon",
            opt_text(x.icon.as_deref()),
            opt_text(y.icon.as_deref()),
        ),
        (
            "docs",
            opt_text(x.docs.as_deref()),
            opt_text(y.docs.as_deref()),
        ),
        (
            "preview",
            opt_text(x.preview.as_deref()),
            opt_text(y.preview.as_deref()),
        ),
    ];
    checks
        .iter()
        .find(|(_, u, v)| u != v)
        .map(|(field, u, v)| format!("components[{key}].{field} a={u} b={v}"))
}

fn libraries_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    let keys_a: Vec<String> = a.libraries.keys().cloned().collect();
    let keys_b: Vec<String> = b.libraries.keys().cloned().collect();
    for key in union_keys(&keys_a, &keys_b) {
        match (a.libraries.get(key), b.libraries.get(key)) {
            (Some(_), None) => return Some(format!("libraries[{key}] missing_in_b")),
            (None, Some(_)) => return Some(format!("libraries[{key}] missing_in_a")),
            (Some(x), Some(y)) => {
                if let Some(div) = library_divergence(key, x, y) {
                    return Some(div);
                }
            }
            (None, None) => {}
        }
    }
    None
}

fn library_divergence(key: &str, x: &SwcLibrary, y: &SwcLibrary) -> Option<String> {
    if x.scripts.len() != y.scripts.len() {
        return Some(format!(
            "libraries[{key}].scripts_count a={} b={}",
            x.scripts.len(),
            y.scripts.len()
        ));
    }
    for (i, (sx, sy)) in x.scripts.iter().zip(y.scripts.iter()).enumerate() {
        if sx.name != sy.name {
            return Some(format!(
                "libraries[{key}].scripts[{i}].name a={} b={}",
                sx.name, sy.name
            ));
        }
        if sx.signature_checksum != sy.signature_checksum {
            return Some(format!(
                "libraries[{key}].scripts[{i}].signature_checksum a={} b={}",
                opt_num(sx.signature_checksum),
                opt_num(sy.signature_checksum)
            ));
        }
        if sx.defs != sy.defs {
            return Some(format!(
                "libraries[{key}].scripts[{i}].defs a={} b={}",
                sx.defs.join(","),
                sy.defs.join(",")
            ));
        }
        if sx.deps != sy.deps {
            let render = |deps: &[flex_swc::SwcDependency]| -> String {
                deps.iter()
                    .map(|d| match &d.dep_type {
                        Some(t) => format!("{}:{}", d.id, t),
                        None => d.id.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            };
            return Some(format!(
                "libraries[{key}].scripts[{i}].deps a={} b={}",
                render(&sx.deps),
                render(&sy.deps)
            ));
        }
    }
    if x.externs != y.externs {
        return Some(format!(
            "libraries[{key}].externs a={} b={}",
            x.externs.join(","),
            y.externs.join(",")
        ));
    }
    if x.metadata != y.metadata {
        return Some(format!(
            "libraries[{key}].metadata a={} b={}",
            x.metadata.join(","),
            y.metadata.join(",")
        ));
    }
    digests_divergence(key, x, y)
}

fn digests_divergence(key: &str, x: &SwcLibrary, y: &SwcLibrary) -> Option<String> {
    if x.digests.len() != y.digests.len() {
        return Some(format!(
            "libraries[{key}].digests_count a={} b={}",
            x.digests.len(),
            y.digests.len()
        ));
    }
    for (i, (dx, dy)) in x.digests.iter().zip(y.digests.iter()).enumerate() {
        if dx.digest_type != dy.digest_type || dx.signed != dy.signed || dx.value != dy.value {
            return Some(format!(
                "libraries[{key}].digests[{i}] a={}({},{}) b={}({},{})",
                dx.digest_type, dx.signed, dx.value, dy.digest_type, dy.signed, dy.value
            ));
        }
    }
    None
}

fn files_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    let keys_a: Vec<String> = a.files.keys().cloned().collect();
    let keys_b: Vec<String> = b.files.keys().cloned().collect();
    for key in union_keys(&keys_a, &keys_b) {
        match (a.files.contains_key(key), b.files.contains_key(key)) {
            (true, false) => return Some(format!("files[{key}] missing_in_b")),
            (false, true) => return Some(format!("files[{key}] missing_in_a")),
            _ => {}
        }
    }
    None
}

fn unknown_features_divergence(a: &SwcCatalog, b: &SwcCatalog) -> Option<String> {
    let render = |catalog: &SwcCatalog| -> String {
        catalog
            .unknown_features
            .iter()
            .map(|f| f.name.clone())
            .collect::<Vec<_>>()
            .join(",")
    };
    let (x, y) = (render(a), render(b));
    (x != y).then(|| format!("unknown_features a={x} b={y}"))
}
