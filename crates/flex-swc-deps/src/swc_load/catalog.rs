//! Catalog cause mapping (`CatalogReader` exception texts)
//! and document-order library extraction.

use flex_swc::{ArchiveError, CatalogError, SwcCatalog};

use crate::javahash::JavaHashMap;
use flex_cli_kit::text_io::io_strerror;

use crate::swc_load::{LoadedLibrary, LoadedScript};

/// SAX well-formedness scan (`CatalogReader`'s parser throws
/// on truncated/mismatched documents where the lenient
/// `flex-swc` reader would accept): unclosed elements at EOF
/// give the Xerces premature-end message, mismatched end tags
/// the matching-end-tag message.
pub(super) fn check_wellformed(text: &str) -> Result<(), String> {
    use quick_xml::errors::IllFormedError;
    use quick_xml::events::Event;
    if text.trim().is_empty() {
        return Err("Premature end of file.".to_string());
    }
    let mut reader = quick_xml::Reader::from_str(text);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = true;
    let mut stack: Vec<String> = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => stack.push(e.name().as_ref().to_string()),
            Ok(Event::End(ref e)) => {
                let name = e.name().as_ref().to_string();
                if stack.last().is_some_and(|top| top == &name) {
                    stack.pop();
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(quick_xml::Error::IllFormed(IllFormedError::MismatchedEndTag {
                expected,
                found,
            })) => {
                return Err(format!(
                    "The element type \"{found}\" must be ended by the matching end-tag \"</{expected}>\"."
                ));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    if !stack.is_empty() {
        return Err(
            "XML document structures must start and end within the same entity.".to_string(),
        );
    }
    Ok(())
}

/// Archive-error cause texts (`FilesNotRead` /
/// `NotASwcFile` / `CatalogNotFound` shapes; the `flex-swc`
/// `Display` impls already carry the Java wording).
pub(super) fn archive_cause(e: &ArchiveError) -> String {
    match e {
        ArchiveError::Io(io) => format!("unable to read files: {}", io_strerror(io)),
        other => other.to_string(),
    }
}

/// Catalog-error cause texts mapped to the Java exception
/// messages (`CatalogReader` / `SwcException` properties).
pub(super) fn catalog_cause(e: &CatalogError) -> String {
    match e {
        CatalogError::MissingAttr { attr, .. } => {
            format!("no value was found for required element {attr}.")
        }
        CatalogError::BadInt { value, .. } => format!("For input string: \"{value}\""),
        CatalogError::UnsupportedFeature(name) => {
            format!("an unsupported, required feature within a SWC was found: {name}")
        }
        CatalogError::UnknownElement { element, section } => {
            format!("unknown element {element} found in {section} section in catalog.xml.")
        }
        CatalogError::Xml(msg) => sax_message(msg),
    }
}

/// Approximate the SAX parse message for the common
/// premature-EOF shape; everything else keeps the parser text
/// (documented divergence, as in the digest slice).
fn sax_message(msg: &str) -> String {
    let lower = msg.to_lowercase();
    if lower.contains("eof") || lower.contains("unexpected end") {
        "XML document structures must start and end within the same entity.".to_string()
    } else {
        msg.to_string()
    }
}

/// Libraries of one catalog in Java `HashMap` iteration
/// order: keys inserted in document order (first insert wins
/// the slot; duplicate `<library>` elements merge scripts in
/// the `flex-swc` reader but replace in Java — a documented
/// divergence for pathological catalogs).
pub(super) fn libraries_of(catalog: &SwcCatalog, catalog_text: &str) -> Vec<LoadedLibrary> {
    let doc_order = library_doc_order(catalog_text);
    let mut hash = JavaHashMap::new();
    for path in &doc_order {
        if catalog.libraries.contains_key(path) {
            hash.put(path);
        }
    }
    // Libraries the doc scan missed (namespace-prefixed tags)
    // append in Rust map order; they do not occur in practice.
    let mut ordered_paths = hash.iteration_order();
    if ordered_paths.is_empty() && !catalog.libraries.is_empty() {
        let mut rest: Vec<&String> = catalog.libraries.keys().collect();
        rest.sort_unstable();
        ordered_paths = rest.into_iter().cloned().collect();
    }
    let version_1_0 = catalog
        .versions
        .lib_version
        .as_deref()
        .is_some_and(|v| flex_swc::compare_lib_versions(v, "1.0") == std::cmp::Ordering::Equal);
    ordered_paths
        .into_iter()
        .filter_map(|path| {
            let lib = catalog.libraries.get(&path)?;
            let scripts = lib
                .scripts
                .iter()
                .map(|s| {
                    let mut defs = s.defs.clone();
                    if version_1_0 {
                        defs = defs
                            .iter()
                            .map(|d| flex_ids::QName::parse_any(d).colon().to_string())
                            .collect();
                    }
                    LoadedScript {
                        name: s.name.clone(),
                        modtime: s.modtime,
                        defs,
                        deps: s
                            .deps
                            .iter()
                            .map(|d| (d.dep_type.clone(), d.id.clone()))
                            .collect(),
                    }
                })
                .collect();
            let has_signed_sha256 = lib
                .digests
                .iter()
                .any(|d| d.digest_type == flex_swc::Digest::SHA_256 && d.signed);
            Some(LoadedLibrary {
                path,
                scripts,
                has_signed_sha256,
            })
        })
        .collect()
}

/// `<library path="...">` values in document order.
fn library_doc_order(text: &str) -> Vec<String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let name = e.name().as_ref().to_string();
                let local = name.rsplit(':').next().unwrap_or(&name);
                if local == "library" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == "path" {
                            out.push(
                                a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                    .map_or_else(|_| String::new(), std::borrow::Cow::into_owned),
                            );
                        }
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    out
}
