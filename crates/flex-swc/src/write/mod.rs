//! SWC write path (catalog + `library.swf` + ZIP), splitting the byte
//! builders from the read-only archive/catalog modules.

mod catalog;

pub use catalog::{
    CatalogComponent, CatalogFile, CatalogInput, CatalogScript, assemble_archive, library_swf,
    minimal_abc, render,
};
