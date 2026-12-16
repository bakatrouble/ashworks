//! Unit tests for `flex-linker` (moved from `src/` per the layout rules).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod define_dedup;
mod emission_order;
mod emit_parallel;
mod framework;
mod inheritance;
mod java_hash_oracle;
mod java_hash_split;
mod java_hash_tree;
mod link_assets_images;
mod link_assets_misc;
mod link_basic;
mod link_blessed;
mod link_collect;
mod link_common;
mod link_fxg;
mod link_movie;
mod link_report;
mod link_report_parse;
mod linker_fidelity;
mod movie_blessed;
mod movie_header;
mod movie_layout;
mod movie_repro;
mod postlink;
mod prepare_parallel;
mod prepare_parallel_large;
mod probe_as3type;
mod probe_graph;
mod probe_miscres;
mod registration;
mod report_order;
mod resource_bundles;
mod rsl_entries;
mod stub;
mod swf_parity;
mod why_linked;
mod why_linked_diff;
