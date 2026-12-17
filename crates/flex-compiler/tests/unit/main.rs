//! `flex-compiler` facade tests (public API only): end-to-end
//! compiles through [`flex_compiler::compile`] /
//! [`flex_compiler::compile_argv`], hermetic minimal-config fixtures
//! in the pattern of the mxmlc check-mode tests.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod compile;
