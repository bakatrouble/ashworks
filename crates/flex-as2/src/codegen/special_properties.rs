//! Codegen helper: special_properties.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/special_properties.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports.

const SPECIAL_PROPERTIES: &[&str] = &[
    "_x",
    "_y",
    "_xscale",
    "_yscale",
    "_currentframe",
    "_totalframes",
    "_alpha",
    "_visible",
    "_width",
    "_height",
    "_rotation",
    "_target",
    "_framesloaded",
    "_name",
    "_droptarget",
    "_url",
    "_highquality",
    "_focusrect",
    "_soundbuftime",
    "_quality",
    "_xmouse",
    "_ymouse",
];

#[expect(
    clippy::cast_possible_truncation,
    reason = "property index into a small static table"
)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "property index into a small static table"
)]
pub fn get_special_property(name: &str) -> Option<i32> {
    for (i, prop) in SPECIAL_PROPERTIES.iter().enumerate() {
        if name.eq_ignore_ascii_case(prop) {
            return Some(i as i32);
        }
    }
    None
}
