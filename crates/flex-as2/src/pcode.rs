//! Placeholder for the AVM1 pcode IR module (full port in the
//! codegen slice, FLEX-324 phase 3).
//!
//! Derived from Rascal 0.3.6
//! (`crates/rascal/src/internal/as2_pcode/pcode.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): this slice only
//! declares the `Actions` newtype so `Program.custom_pcodes`
//! keeps its upstream shape (always empty until codegen lands).

use serde::Serialize;

/// A sequence of AVM1 actions (placeholder until phase 3).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Actions {
    pub(crate) actions: Vec<u8>,
}
