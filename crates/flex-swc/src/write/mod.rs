//! SWC write path (catalog + `library.swf` + ZIP), splitting the byte
//! builders from the read-only archive/catalog modules.

mod catalog;

pub use catalog::{
    CatalogComponent, CatalogFile, CatalogInput, CatalogScript, assemble_archive,
    assemble_archive_with_payloads, library_script_payloads, library_swf,
    library_swf_with_payloads, minimal_abc, render,
};
