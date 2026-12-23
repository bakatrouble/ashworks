//! Unit tests for the `abc-core` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod catalog;
mod constant_pool;
mod merge_basic;
mod merge_real;
mod merge_support;
mod model;
mod optimizer;
mod optimizer_const_branch;
mod optimizer_const_fold;
mod optimizer_const_harness;
mod optimizer_fuzz;
mod optimizer_ir;
mod optimizer_ir_lookupswitch;
mod optimizer_passes;
mod optimizer_pure_pop;
mod reader;
mod verify_domains;
