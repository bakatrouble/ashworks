//! Event-loop half of the `catalog.xml` reader: a small `Parser` whose
//! methods handle one XML event each, so the start/empty/end dispatches
//! stay flat instead of nesting inside a single 200-line function.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::{
    CatalogError, apply_version_backfills, attrs, ensure_library, local_name, parse_i64,
    push_digest, push_ext, push_metadata, required,
};
use crate::types::{Digest, SwcCatalog, SwcComponent, SwcDependency, SwcFileEntry, SwcScript};

/// Incremental parse state: the catalog plus the open-element stack.
#[derive(Default)]
struct Parser {
    catalog: SwcCatalog,
    stack: Vec<String>,
    current_library: Option<String>,
    current_script: Option<SwcScript>,
    in_metadata: bool,
    in_digests: bool,
    /// 1.1-position digests: `<digests>` outside any `<library>` (the
    /// `TODODJL` legacy branch attaches them to `library.swf` on endElement).
    top_level_digests: Vec<Digest>,
    /// `CatalogReader.isNewerLibVersion` cache (CatalogReader.java:72):
    /// the first non-null lib version's `compareMajor=false` verdict,
    /// reused for every later unknown record in this parse.
    newer_lib_version_cache: Option<bool>,
}

/// Parse one `catalog.xml` document.
pub fn parse_catalog_xml(xml: &str) -> Result<SwcCatalog, CatalogError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut parser = Parser::default();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = local_name(e.name().as_ref());
                parser.on_start(&name, e)?;
                parser.stack.push(name);
            }
            Ok(Event::Empty(ref e)) => {
                let name = local_name(e.name().as_ref());
                let parent = parser.stack.last().cloned().unwrap_or_default();
                parser.on_empty(&name, &parent, e)?;
            }
            Ok(Event::End(ref e)) => {
                let name = local_name(e.name().as_ref());
                parser.on_end(&name);
                parser.stack.pop();
            }
            Ok(Event::Text(ref e)) => {
                // `<ext>com.foo.Bar</ext>` carries the extern name as text.
                if parser.stack.last().is_some_and(|p| p == "ext") {
                    let text = e.xml_content(quick_xml::XmlVersion::Implicit1_0);
                    let trimmed = text.trim().to_string();
                    if !trimmed.is_empty() {
                        push_ext(
                            &mut parser.catalog,
                            parser.current_library.as_deref(),
                            &trimmed,
                        );
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(CatalogError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }

    Ok(parser.finish())
}

impl Parser {
    /// Open-element handler: container toggles, feature flags, components,
    /// libraries and script headers.
    fn on_start(&mut self, name: &str, e: &BytesStart) -> Result<(), CatalogError> {
        // Unknown records inside the libraries/library/script subtree are
        // hard errors (like `CatalogReader.handleUnknownRecord`), tolerated
        // only for SWCs newer than the compiler's library version. Other
        // sections stay lenient.
        if !is_known_record(name) && !name.starts_with("feature-") {
            self.reject_unknown(name)?;
        }
        match name {
            "flex" => {
                if self.stack.last().is_some_and(|p| p == "versions") {
                    let m = attrs(e, "flex")?;
                    self.catalog.versions.flex_version = m.get("version").cloned();
                    self.catalog.versions.flex_build = m.get("build").cloned();
                    self.catalog.versions.minimum_version =
                        m.get("minimumSupportedVersion").cloned();
                }
            }
            "feature-debug" => self.catalog.features.debug = true,
            "feature-script-deps" => self.catalog.features.script_deps = true,
            "feature-external-deps" => self.catalog.features.external_deps = true,
            "feature-components" => self.catalog.features.components = true,
            "feature-files" => self.catalog.features.files = true,
            "component" => {
                let (class_name, component) = component_from_attrs(e, "component")?;
                self.catalog.components.insert(class_name, component);
            }
            "library" => {
                let m = attrs(e, "library")?;
                let path = required(&m, "library", "path")?;
                ensure_library(&mut self.catalog, &path);
                self.current_library = Some(path);
            }
            "script" => {
                self.current_script = Some(script_from_attrs(e)?);
            }
            "keep-as3-metadata" => self.in_metadata = true,
            "digests" => self.in_digests = true,
            other if other.starts_with("feature-") => {
                // Unknown feature flag (e.g. a newer compiler's
                // `<feature-method-deps/>`): ignored unless required.
                self.record_unknown_feature(e, other)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Empty-element handler: singletons (`<swc version/>`, `<flex/>`,
    /// feature flags), components, self-closed scripts and leaf records
    /// (`<def/>`, `<dep/>`, `<file/>`, `<digest/>`, `<metadata/>`).
    fn on_empty(&mut self, name: &str, parent: &str, e: &BytesStart) -> Result<(), CatalogError> {
        if !is_known_record(name) && !name.starts_with("feature-") {
            self.reject_unknown(name)?;
        }
        match name {
            "swc" if parent == "versions" => {
                let m = attrs(e, "swc")?;
                self.catalog.versions.lib_version = m.get("version").cloned();
            }
            "flex" if parent == "versions" => {
                let m = attrs(e, "flex")?;
                self.catalog.versions.flex_version = m.get("version").cloned();
                self.catalog.versions.flex_build = m.get("build").cloned();
                self.catalog.versions.minimum_version = m.get("minimumSupportedVersion").cloned();
            }
            "feature-debug" => self.catalog.features.debug = true,
            "feature-script-deps" => self.catalog.features.script_deps = true,
            "feature-external-deps" => self.catalog.features.external_deps = true,
            "feature-components" => self.catalog.features.components = true,
            "feature-files" => self.catalog.features.files = true,
            "component" => {
                let (class_name, component) = component_from_attrs(e, "component")?;
                self.catalog.components.insert(class_name, component);
            }
            "script" => {
                // Self-closed `<script …/>` with no children.
                let script = script_from_attrs(e)?;
                if let Some(path) = self.current_library.clone() {
                    ensure_library(&mut self.catalog, &path);
                    if let Some(lib) = self.catalog.libraries.get_mut(&path) {
                        lib.scripts.push(script);
                    }
                }
            }
            "def" => {
                let m = attrs(e, "def")?;
                let id = required(&m, "def", "id")?;
                if let Some(script) = self.current_script.as_mut() {
                    script.defs.push(id);
                }
            }
            "dep" => {
                let m = attrs(e, "dep")?;
                let dep = SwcDependency {
                    id: required(&m, "dep", "id")?,
                    dep_type: m.get("type").cloned(),
                };
                if let Some(script) = self.current_script.as_mut() {
                    script.deps.push(dep);
                }
            }
            "file" => {
                let m = attrs(e, "file")?;
                let path = required(&m, "file", "path")?;
                let modtime = parse_i64(&m, "file", "mod", true)?.unwrap_or(0);
                self.catalog
                    .files
                    .insert(path.clone(), SwcFileEntry { path, modtime });
            }
            "digest" => {
                let m = attrs(e, "digest")?;
                let digest = Digest {
                    digest_type: required(&m, "digest", "type")?,
                    signed: m.get("signed").is_some_and(|v| v == "true"),
                    value: required(&m, "digest", "value")?,
                };
                if self.in_digests {
                    if self.current_library.is_some() {
                        push_digest(&mut self.catalog, self.current_library.as_deref(), digest);
                    } else {
                        // 1.1 legacy position (outside `<library>`);
                        // attached to `library.swf` at end of parse.
                        self.top_level_digests.push(digest);
                    }
                }
            }
            "metadata" => {
                if self.in_metadata {
                    let m = attrs(e, "metadata")?;
                    let meta_name = required(&m, "metadata", "name")?;
                    push_metadata(
                        &mut self.catalog,
                        self.current_library.as_deref(),
                        meta_name,
                    );
                }
            }
            other if other.starts_with("feature-") => {
                self.record_unknown_feature(e, other)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Close-element handler: flush open scripts, clear the open library
    /// and container toggles.
    fn on_end(&mut self, name: &str) {
        match name {
            "script" => {
                if let Some(script) = self.current_script.take()
                    && let Some(path) = self.current_library.clone()
                {
                    ensure_library(&mut self.catalog, &path);
                    if let Some(lib) = self.catalog.libraries.get_mut(&path) {
                        lib.scripts.push(script);
                    }
                }
            }
            "library" => self.current_library = None,
            "keep-as3-metadata" => self.in_metadata = false,
            "digests" => self.in_digests = false,
            _ => {}
        }
    }

    /// Record one unknown `<feature-*>` element (the lenient reader keeps
    /// them; [`super::parse_catalog_xml_strict`] rejects required ones).
    fn record_unknown_feature(&mut self, e: &BytesStart, name: &str) -> Result<(), CatalogError> {
        let m = attrs(e, name)?;
        self.catalog
            .unknown_features
            .push(crate::types::UnknownFeature {
                name: name.to_string(),
                required: m.get("required").is_some_and(|v| v == "true"),
            });
        Ok(())
    }

    /// `CatalogReader.IsNewerLibVersion` (CatalogReader.java:612-620):
    /// compute `VersionInfo.IsNewerLibVersion(libVersion, false)` —
    /// both major and minor compared — once per reader and cache it;
    /// later calls return the cache even if the version text changed.
    /// The null guard of `handleUnknownRecord` (CatalogReader.java:144)
    /// means a missing version is never newer and never populates
    /// the cache.
    fn is_newer_lib_version_cached(&mut self) -> bool {
        if let Some(cached) = self.newer_lib_version_cache {
            return cached;
        }
        let Some(lib_version) = self.catalog.versions.lib_version.clone() else {
            return false;
        };
        let computed = super::is_newer_lib_version_with_compare_major(Some(&lib_version), false);
        self.newer_lib_version_cache = Some(computed);
        computed
    }

    /// Reject an unknown record inside the libraries/library/script subtree
    /// (`CatalogReader.handleUnknownRecord`): the container is `libraries`
    /// for direct `<libraries>` children and `script` for anything inside
    /// `<library>`/`<script>`. Tolerated (ignored) only when the catalog's
    /// library version is already known to be newer than the compiler's
    /// under the cached `compareMajor=false` check.
    fn reject_unknown(&mut self, name: &str) -> Result<(), CatalogError> {
        let container = if self.stack.iter().any(|s| s == "script")
            || self.current_library.is_some()
            || self.stack.iter().any(|s| s == "library")
        {
            "script"
        } else if self.stack.last().is_some_and(|p| p == "libraries") {
            "libraries"
        } else {
            return Ok(());
        };
        if self.is_newer_lib_version_cached() {
            return Ok(());
        }
        Err(CatalogError::UnknownElement {
            element: name.to_string(),
            section: container.to_string(),
        })
    }

    /// End-of-document fixups: attach 1.1 top-level digests to
    /// `library.swf`, then fold 1.0 defs and backfill pre-1.2 metadata.
    fn finish(mut self) -> SwcCatalog {
        if self.catalog.versions.lib_version.as_deref() == Some("1.1")
            && !self.top_level_digests.is_empty()
        {
            ensure_library(&mut self.catalog, crate::archive::LIBRARY_SWF);
            if let Some(lib) = self.catalog.libraries.get_mut(crate::archive::LIBRARY_SWF) {
                lib.digests.append(&mut self.top_level_digests);
            }
        }

        apply_version_backfills(&mut self.catalog);

        self.catalog
    }
}

/// Element names the reader understands anywhere in a catalog (both
/// `<x>…</x>` and `<x/>` shapes); anything else inside the
/// libraries/library/script subtree is an `UnknownElementInCatalog`.
fn is_known_record(name: &str) -> bool {
    matches!(
        name,
        "swc"
            | "versions"
            | "flex"
            | "features"
            | "components"
            | "component"
            | "libraries"
            | "library"
            | "script"
            | "def"
            | "dep"
            | "files"
            | "file"
            | "digests"
            | "digest"
            | "keep-as3-metadata"
            | "metadata"
            | "ext"
    )
}

/// Build one `<script name mod signatureChecksum?>` record from its attrs.
fn script_from_attrs(e: &BytesStart) -> Result<SwcScript, CatalogError> {
    let m = attrs(e, "script")?;
    let name = required(&m, "script", "name")?;
    let modtime = parse_i64(&m, "script", "mod", true)?.unwrap_or(0);
    let sig = parse_i64(&m, "script", "signatureChecksum", false)?;
    Ok(SwcScript {
        name,
        modtime,
        signature_checksum: sig,
        ..Default::default()
    })
}

/// Build one `<component className …>` record from its attrs.
fn component_from_attrs(
    e: &BytesStart,
    element: &str,
) -> Result<(String, SwcComponent), CatalogError> {
    let m = attrs(e, element)?;
    let class_name = required(&m, element, "className")?;
    Ok((
        class_name.clone(),
        SwcComponent {
            class_name,
            name: m.get("name").cloned(),
            uri: m.get("uri").cloned(),
            icon: m.get("icon").cloned(),
            docs: m.get("docs").cloned(),
            preview: m.get("preview").cloned(),
        },
    ))
}
