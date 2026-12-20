//! `Parser` element handlers (the Java reader-class actions:
//! script/library/metadata/digest publishing, versions,
//! features, components).

use std::collections::HashSet;

use super::attrs::{attr, optional_long, required_attr, required_long};
use quick_xml::events::BytesStart;

use super::{DIGEST_NPE_TEXT, Frame, OrderedLibrary, OrderedScript, Parser};
use crate::catalog::CatalogError;
use crate::types::SwcComponent;

impl Parser {
    /// ScriptReader child dispatch (also handles library-level
    /// `keep-as3-metadata`/`digests` delegation and tossed `<ext>`).
    pub(super) fn library_child(
        &mut self,
        name: &str,
        e: &BytesStart,
        push: bool,
    ) -> Result<(), CatalogError> {
        match name {
            "script" => {
                self.script_name = Some(required_attr(e, "script", "name")?);
                self.script_mod = required_long(e, "script", "mod")?;
                self.script_sig = optional_long(e, "script", "signatureChecksum")?;
                if push {
                    self.stack.push(Frame::Script);
                } else {
                    self.flush_script();
                }
            }
            "def" => {
                let id = required_attr(e, "def", "id")?;
                let id = if self.is_version_1_0 {
                    flex_ids::QName::parse_any(&id).colon().to_string()
                } else {
                    id
                };
                self.pending_defs.push(id);
                if push {
                    self.stack.push(Frame::Inner);
                }
            }
            "dep" => {
                let id = required_attr(e, "dep", "id")?;
                let ty = attr(e, "dep", "type")?;
                self.pending_deps.push((ty, id));
                if push {
                    self.stack.push(Frame::Inner);
                }
            }
            "keep-as3-metadata" => {
                if push {
                    self.metadata_block.clear();
                    self.stack.push(Frame::Metadata);
                } else {
                    self.flush_metadata_block();
                }
            }
            "digests" => {
                self.digest_library = self.current_library.or(self.digest_library);
                if push {
                    self.stack.push(Frame::Digests);
                } else {
                    self.end_digests()?;
                }
            }
            "ext" => {
                if push {
                    self.stack.push(Frame::Inner);
                }
            }
            _ => {
                self.unknown("script", name)?;
                if push {
                    self.stack.push(Frame::Inner);
                }
            }
        }
        Ok(())
    }

    pub(super) fn version_element(
        &mut self,
        name: &str,
        e: &BytesStart,
    ) -> Result<(), CatalogError> {
        match name {
            "flex" => {
                self.catalog.versions.flex_version = Some(required_attr(e, "flex", "version")?);
                self.catalog.versions.flex_build = attr(e, "flex", "build")?;
                self.catalog.versions.minimum_version = attr(e, "flex", "minimumSupportedVersion")?;
            }
            "swc" => {
                let version = required_attr(e, "swc", "version")?;
                self.is_version_1_0 = version == "1.0";
                self.catalog.versions.lib_version = Some(version);
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn feature_element(
        &mut self,
        name: &str,
        e: &BytesStart,
    ) -> Result<(), CatalogError> {
        match name {
            "feature-debug" => self.catalog.features.debug = true,
            "feature-external-deps" => self.catalog.features.external_deps = true,
            "feature-script-deps" => self.catalog.features.script_deps = true,
            "feature-components" => self.catalog.features.components = true,
            "feature-files" => self.catalog.features.files = true,
            _ => {
                let req = attr(e, name, "required")?;
                if req.is_some_and(|v| v.eq_ignore_ascii_case("true")) {
                    return Err(CatalogError::Xml(format!(
                        "an unsupported, required feature within a SWC was found: {name}"
                    )));
                }
            }
        }
        Ok(())
    }

    pub(super) fn add_component(&mut self, e: &BytesStart) -> Result<(), CatalogError> {
        let class_name = required_attr(e, "component", "className")?;
        let component = SwcComponent {
            class_name: class_name.clone(),
            name: attr(e, "component", "name")?,
            uri: attr(e, "component", "uri")?,
            icon: attr(e, "component", "icon")?,
            docs: attr(e, "component", "docs")?,
            preview: attr(e, "component", "preview")?,
        };
        // components.put(className, comp): replace keeps the slot.
        if let Some(slot) = self
            .catalog
            .components
            .iter_mut()
            .find(|c| c.class_name == class_name)
        {
            *slot = component;
        } else {
            self.catalog.components.push(component);
        }
        Ok(())
    }

    pub(super) fn start_library(&mut self, e: &BytesStart) -> Result<(), CatalogError> {
        let path = required_attr(e, "library", "path")?;
        // libraries.put(path, lib): a repeat replaces the library.
        let idx = if let Some(slot) = self.catalog.libraries.iter().position(|l| l.path == path) {
            self.catalog.libraries[slot] = OrderedLibrary {
                path: path.clone(),
                ..Default::default()
            };
            slot
        } else {
            self.catalog.libraries.push(OrderedLibrary {
                path: path.clone(),
                ..Default::default()
            });
            self.catalog.libraries.len() - 1
        };
        self.current_library = Some(idx);
        // scriptReader.clear()
        self.script_name = None;
        self.script_mod = -1;
        self.script_sig = None;
        self.pending_defs.clear();
        self.pending_deps.clear();
        Ok(())
    }

    pub(super) fn end_library(&mut self) {
        self.current_library = None;
    }

    pub(super) fn flush_script(&mut self) {
        if let Some(idx) = self.current_library {
            let script = OrderedScript {
                name: self.script_name.take().unwrap_or_default(),
                modtime: self.script_mod,
                signature_checksum: self.script_sig.take(),
                defs: std::mem::take(&mut self.pending_defs),
                deps: std::mem::take(&mut self.pending_deps),
            };
            self.catalog.libraries[idx].scripts.push(script);
        }
        self.script_mod = -1;
    }

    /// `MetadataReader.endElement`: the block's entries merge
    /// into the library set in recorded order (first occurrence
    /// within the block wins).
    pub(super) fn flush_metadata_block(&mut self) {
        if let Some(idx) = self.current_library {
            let mut seen: HashSet<&str> = HashSet::new();
            for name in &self.metadata_block {
                if seen.insert(name.as_str()) {
                    self.catalog.libraries[idx]
                        .metadata_insertions
                        .push(name.clone());
                }
            }
        }
        self.metadata_block.clear();
    }

    /// `DigestReader.endElement` (CatalogReader.java:468-490),
    /// including the 1.1 publish-to-`library.swf` rule and the
    /// null-`currentLibrary` NPE for stray top-level blocks.
    pub(super) fn end_digests(&mut self) -> Result<(), CatalogError> {
        if self.catalog.versions.lib_version.as_deref() == Some("1.1") {
            if let Some(lib) = self
                .catalog
                .libraries
                .iter_mut()
                .find(|l| l.path == crate::archive::LIBRARY_SWF)
            {
                lib.digests = std::mem::take(&mut self.digest_buffer);
            }
            return Ok(());
        }
        match self.digest_library {
            Some(idx) => {
                let block = std::mem::take(&mut self.digest_buffer);
                self.catalog.libraries[idx].digests = block;
                Ok(())
            }
            None => Err(CatalogError::Xml(DIGEST_NPE_TEXT.to_string())),
        }
    }
}
