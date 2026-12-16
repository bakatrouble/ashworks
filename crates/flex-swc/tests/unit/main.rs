//! Unit tests for the `flex-swc` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod archive;
mod archive_entries;
mod catalog_doc_order;
mod catalog_parse;
mod catalog_writer;
mod chains;
mod context_merge;
mod digest_rsl;
mod digest_slots;
mod end_to_end;
mod export;
mod javahash_tree;
mod library_index;
mod limits;
mod load_recursive_cycle;
mod member_data;
mod metadata_bundle;
mod names;
mod parallel_load;
mod probe_adapt;
mod probe_as3type;
mod probe_names;
mod probe_resid;
mod probe_swcpack;
mod probe_zip;
mod reference_errors;
mod rsl_verify;
mod stub;
mod support;
mod version_info;
mod write;
