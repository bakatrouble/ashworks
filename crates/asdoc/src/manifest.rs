//! Namespace manifests for `-doc-namespaces`
//! (`flex2.compiler.common.NamespacesConfiguration`,
//! `NamespacesConfiguration.java:106-176`; `SwcAPI
//! .setupNamespaceComponents`, `SwcAPI.java:83-150`).
//!
//! `-namespace uri,manifest` (alias `-compiler.namespaces.namespace`)
//! maps a URI to a component manifest file. A manifest is XML with
//! `<componentPackage>` holding `<component id="…" class="…"/>`
//! entries; `-doc-namespaces` lists the URIs whose manifest classes
//! are to be documented. This port reads manifests from the command
//! line only (the `flex-config.xml` namespace section is not wired
//! through `flex-config`; documented gap).

use std::collections::BTreeMap;
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::Event;

/// Flatten `-namespace` values into `(uri, manifest)` pairs. Each
/// occurrence supplies two arguments, either space-separated
/// (`-namespace uri manifest`) or comma-joined (`-namespace=uri,manifest`;
/// Java splits non-path list variables on `,`,
/// `CommandLineConfigurator.java:182-186`).
pub fn namespace_pairs(raw: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut flat: Vec<String> = Vec::new();
    for value in raw {
        for piece in value.split(',') {
            flat.push(piece.trim().to_string());
        }
    }
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    if flat.len() < 2 || flat.iter().any(String::is_empty) {
        return Err(
            "command line: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"
                .to_string(),
        );
    }
    if !flat.len().is_multiple_of(2) {
        return Err(
            "command line: Error: the 'namespace' configuration variable requires at least one manifest file to be specified"
                .to_string(),
        );
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < flat.len() {
        out.push((flat[i].clone(), flat[i + 1].clone()));
        i += 2;
    }
    Ok(out)
}

/// Load every manifest file named in `pairs` (missing/unreadable
/// file is the reference `command line: Error: unable to open`
/// configuration error). Returns `uri -> manifest path`.
pub fn load_namespace_map(pairs: &[(String, String)]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for (uri, manifest) in pairs {
        if !Path::new(manifest).is_file() {
            return Err(format!("command line: Error: unable to open '{manifest}'"));
        }
        map.entry(uri.clone()).or_insert_with(|| manifest.clone());
    }
    Ok(map)
}

/// Parse a manifest file's component class list (`class` attributes
/// of `<component>` elements, in document order).
pub fn manifest_classes(path: &str) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Error: unable to open '{path}': {e}"))?;
    let mut reader = Reader::from_str(&text);
    let mut classes: Vec<String> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                if e.name().as_ref() == "component" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == "class" {
                            let value = attr.value.to_string();
                            if !classes.contains(&value) {
                                classes.push(value);
                            }
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(format!(
                    "Error: '{path}' could not be parsed as a manifest: {e}"
                ));
            }
            _ => {}
        }
    }
    Ok(classes)
}
