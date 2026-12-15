//! Unit tests for the `flex-swc` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod archive;
mod catalog_parse;
mod chains;
mod context_merge;
mod digest_rsl;
mod end_to_end;
mod library_index;
mod limits;
mod member_data;
mod names;
mod probe_adapt;
mod probe_zip;
mod reference_errors;
mod rsl_verify;
mod stub;
mod support;
mod version_info;
mod write;
