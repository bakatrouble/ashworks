//! Ordered, Java-strict `catalog.xml` parse for the DigestTool
//! re-export path — mirrors `CatalogReader`'s reader-class
//! dispatch (`CatalogReader.java:137-560`) instead of the lenient
//! [`crate::catalog::parse_catalog_xml`]: unknown elements throw
//! `UnknownElementInCatalog` (tolerated only for newer library
//! versions), `<ext>` text is tossed, metadata `<keep-as3-metadata>`
//! blocks merge through a temporary `HashSet` on block end, and
//! `<digests>` blocks publish through the shared reader map
//! (including the 1.1/NPE quirks at `CatalogReader.java:468-490`).
//! Collections keep document insertion sequences; the export
//! renderer applies the Java collection semantics (hash-map
//! order, tree-set defs) from those sequences.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::catalog::{CatalogError, is_newer_lib_version_with_compare_major};
use crate::types::{Digest, SwcComponent, SwcFeatures, Versions};

mod attrs;
mod handlers;

pub use attrs::digests_in_recorded_order;
use attrs::{digest_from_attrs, local_name, required_attr, required_long, unknown_error};

/// Helpful-NPE text Java 17 produces for a non-1.1 top-level
/// `<digests>` block before any library delegated the digest
/// reader (`CatalogReader.DigestReader.endElement`):
/// `currentLibrary.setDigests(...)` on a null field.
pub const DIGEST_NPE_TEXT: &str = "Cannot invoke \"flex2.compiler.swc.SwcLibrary.setDigests(java.util.Map)\" because \"this.currentLibrary\" is null";

/// One `<script>` with reader-order defs/deps.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OrderedScript {
    pub name: String,
    pub modtime: i64,
    pub signature_checksum: Option<i64>,
    pub defs: Vec<String>,
    /// `(type, id)` in document order; `None` type is a typeless dep.
    pub deps: Vec<(Option<String>, String)>,
}

/// One `<library>`: scripts in document order, the insertion
/// sequence fed into its metadata `HashSet` (per-block temp-set
/// order applied at parse), and the last published digests.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OrderedLibrary {
    pub path: String,
    pub scripts: Vec<OrderedScript>,
    pub metadata_insertions: Vec<String>,
    pub digests: Vec<Digest>,
}

/// Whole catalog in document order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OrderedCatalog {
    pub versions: Versions,
    pub features: SwcFeatures,
    pub components: Vec<SwcComponent>,
    pub libraries: Vec<OrderedLibrary>,
}

/// Element context stack frame (the Java reader classes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    Root,
    Versions,
    Features,
    Components,
    Libraries,
    Library,
    Script,
    Metadata,
    Digests,
    Files,
    /// Swallowed subtree (unknown-but-tolerated, `<ext>`, leaves).
    Inner,
}

/// Incremental strict-parse state.
#[derive(Default)]
struct Parser {
    catalog: OrderedCatalog,
    stack: Vec<Frame>,
    current_library: Option<usize>,
    /// ScriptReader pending state (cleared at library start and
    /// after each `</script>`, `CatalogReader.ScriptReader.clear`).
    script_name: Option<String>,
    script_mod: i64,
    script_sig: Option<i64>,
    pending_defs: Vec<String>,
    pending_deps: Vec<(Option<String>, String)>,
    /// MetadataReader per-block accumulator.
    metadata_block: Vec<String>,
    /// CatalogReader-level digest map insertion sequence.
    digest_buffer: Vec<Digest>,
    /// DigestReader.currentLibrary (persists across blocks).
    digest_library: Option<usize>,
    is_version_1_0: bool,
    newer_cache: Option<bool>,
}

/// Parse one `catalog.xml` document Java-strictly.
pub fn parse_catalog_ordered(xml: &str) -> Result<OrderedCatalog, CatalogError> {
    if xml.trim().is_empty() {
        // Java SAX on an empty stream: "Premature end of file."
        return Err(CatalogError::Xml("Premature end of file.".to_string()));
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut parser = Parser::default();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => parser.on_start(e)?,
            Ok(Event::Empty(ref e)) => parser.on_empty(e)?,
            Ok(Event::End(ref e)) => parser.on_end(e)?,
            Ok(Event::Eof) => break,
            Err(e) => return Err(CatalogError::Xml(e.to_string())),
            _ => {}
        }
        buf.clear();
    }
    Ok(parser.catalog)
}

impl Parser {
    fn context(&self) -> Frame {
        self.stack.last().copied().unwrap_or(Frame::Inner)
    }

    /// `CatalogReader.handleUnknownRecord`: throw unless the (cached)
    /// newer-lib-version check tolerates the record.
    fn unknown(&mut self, container: &str, current: &str) -> Result<bool, CatalogError> {
        let Some(lib) = self.catalog.versions.lib_version.clone() else {
            return Err(unknown_error(container, current));
        };
        let newer = *self
            .newer_cache
            .get_or_insert_with(|| is_newer_lib_version_with_compare_major(Some(&lib), false));
        if newer {
            Ok(true)
        } else {
            Err(unknown_error(container, current))
        }
    }

    fn on_start(&mut self, e: &BytesStart) -> Result<(), CatalogError> {
        let name = local_name(e.name().as_ref());
        if self.stack.is_empty() {
            // Document element: SwcReader dispatch.
            if name == "swc" {
                self.stack.push(Frame::Root);
                return Ok(());
            }
            self.unknown("swc", &name)?;
            self.stack.push(Frame::Inner);
            return Ok(());
        }
        match self.context() {
            Frame::Root => match name.as_str() {
                "versions" => self.stack.push(Frame::Versions),
                "features" => self.stack.push(Frame::Features),
                "components" => self.stack.push(Frame::Components),
                "libraries" => self.stack.push(Frame::Libraries),
                "files" => self.stack.push(Frame::Files),
                "digests" => {
                    self.stack.push(Frame::Digests);
                }
                "swc" => self.stack.push(Frame::Root),
                _ => {
                    self.unknown("swc", &name)?;
                    self.stack.push(Frame::Inner);
                }
            },
            Frame::Versions => {
                self.version_element(&name, e)?;
                self.stack.push(Frame::Inner);
            }
            Frame::Features => {
                self.feature_element(&name, e)?;
                self.stack.push(Frame::Inner);
            }
            Frame::Components => {
                if name == "component" {
                    self.add_component(e)?;
                } else {
                    self.unknown("components", &name)?;
                }
                self.stack.push(Frame::Inner);
            }
            Frame::Libraries => {
                if name == "library" {
                    self.start_library(e)?;
                    self.stack.push(Frame::Library);
                } else {
                    self.unknown("libraries", &name)?;
                    self.stack.push(Frame::Inner);
                }
            }
            Frame::Library | Frame::Script => self.library_child(&name, e, true)?,
            Frame::Metadata => {
                if name == "metadata" {
                    self.metadata_block
                        .push(required_attr(e, "metadata", "name")?);
                } else {
                    self.unknown("metadata", &name)?;
                }
                self.stack.push(Frame::Inner);
            }
            Frame::Digests => {
                if name == "digest" {
                    self.digest_buffer.push(digest_from_attrs(e)?);
                } else {
                    self.unknown("digests", &name)?;
                }
                self.stack.push(Frame::Inner);
            }
            Frame::Files => {
                if name == "file" {
                    required_attr(e, "file", "path")?;
                    required_long(e, "file", "mod")?;
                } else {
                    self.unknown("files", &name)?;
                }
                self.stack.push(Frame::Inner);
            }
            Frame::Inner => self.stack.push(Frame::Inner),
        }
        Ok(())
    }

    fn on_empty(&mut self, e: &BytesStart) -> Result<(), CatalogError> {
        let name = local_name(e.name().as_ref());
        if self.stack.is_empty() {
            if name == "swc" {
                return Ok(());
            }
            self.unknown("swc", &name)?;
            return Ok(());
        }
        match self.context() {
            Frame::Root => match name.as_str() {
                "digests" => self.end_digests()?,
                "versions" | "features" | "components" | "libraries" | "files" | "swc" => {}
                _ => {
                    self.unknown("swc", &name)?;
                }
            },
            Frame::Versions => self.version_element(&name, e)?,
            Frame::Features => self.feature_element(&name, e)?,
            Frame::Components => {
                if name == "component" {
                    self.add_component(e)?;
                } else {
                    self.unknown("components", &name)?;
                }
            }
            Frame::Libraries => {
                if name == "library" {
                    self.start_library(e)?;
                    self.end_library();
                } else {
                    self.unknown("libraries", &name)?;
                }
            }
            Frame::Library | Frame::Script => self.library_child(&name, e, false)?,
            Frame::Metadata => {
                if name == "metadata" {
                    self.metadata_block
                        .push(required_attr(e, "metadata", "name")?);
                } else {
                    self.unknown("metadata", &name)?;
                }
            }
            Frame::Digests => {
                if name == "digest" {
                    self.digest_buffer.push(digest_from_attrs(e)?);
                } else {
                    self.unknown("digests", &name)?;
                }
            }
            Frame::Files => {
                if name == "file" {
                    required_attr(e, "file", "path")?;
                    required_long(e, "file", "mod")?;
                } else {
                    self.unknown("files", &name)?;
                }
            }
            Frame::Inner => {}
        }
        Ok(())
    }

    fn on_end(&mut self, e: &quick_xml::events::BytesEnd) -> Result<(), CatalogError> {
        let name = local_name(e.name().as_ref());
        let frame = self.stack.pop().unwrap_or(Frame::Inner);
        match frame {
            Frame::Script if name == "script" => self.flush_script(),
            Frame::Metadata => self.flush_metadata_block(),
            Frame::Digests => self.end_digests()?,
            Frame::Library => self.end_library(),
            _ => {}
        }
        Ok(())
    }
}
