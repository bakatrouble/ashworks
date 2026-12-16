//! SWC write path (catalog + `library.swf` + ZIP), splitting the byte
//! builders from the read-only archive/catalog modules.

mod catalog;
pub mod dostime;
pub mod export;
pub mod javahash;
mod ordered_catalog;
mod render;
mod shared;
mod zipout;

pub use catalog::{
    CatalogComponent, CatalogFile, CatalogInput, CatalogScript, assemble_archive,
    assemble_archive_with_payloads, library_script_payloads, library_swf,
    library_swf_with_payloads, minimal_abc, render,
};
pub use export::{ExportArchive, ExportError, set_library_digest};
pub use ordered_catalog::{
    DIGEST_NPE_TEXT, OrderedCatalog, OrderedLibrary, OrderedScript, parse_catalog_ordered,
};
pub use render::render_export_catalog;
pub use zipout::persist_export;
