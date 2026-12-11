// SPDX-License-Identifier: LGPL-3.0-or-later
//! Unit tests for the `abc-transplant` crate (one module per topic).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

mod batch;
mod codec_props;
mod common;
mod delete;
mod dump;
mod merge;
mod opcodes;
mod plan;
mod spec;
mod splice;
mod switch_fixup;
mod verify;
mod walk;
