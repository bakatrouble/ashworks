//! Codegen helper: constants.
//!
//! Derived from Rascal 0.3.6 (`crates/rascal/src/internal/as2_codegen/constants.rs`, commit
//! `3f1a80c85dcc657cf4a67b72754b9c7869a6d9c5`).
//! Copyright (c) 2025 Nathan Adams
//! Licensed under the Apache License, Version 2.0; see the repository
//! root `LICENSE` and `NOTICE` ("Rascal" entry).
//! Modified for this repository (FLEX-324): moved verbatim except imports.

use crate::pcode::PushValue;
use std::collections::HashMap;

#[derive(Debug)]
pub struct Constants {
    strings: Vec<String>,
    lookup: HashMap<String, u16>,
    tag_length: u16,
}

impl Default for Constants {
    fn default() -> Self {
        Self {
            strings: Vec::new(),
            lookup: HashMap::new(),
            tag_length: 2, // We start off with 2 for the length of strings (as u16)
        }
    }
}

impl Constants {
    pub fn empty() -> Self {
        Self::default()
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "pool length is bounds-checked above (u16::MAX)"
    )]
    pub fn add(&mut self, string: &str) -> PushValue {
        if let Some(index) = self.lookup.get(string) {
            return PushValue::Constant(*index);
        }
        if let Ok(str_length_with_null) = u16::try_from(string.len() + 1)
            && let Some(potential_length) = self.tag_length.checked_add(str_length_with_null)
            && self.strings.len() < u16::MAX as usize
        {
            self.tag_length = potential_length;
            let index = self.strings.len() as u16;
            self.strings.push(string.to_owned());
            self.lookup.insert(string.to_owned(), index);
            return PushValue::Constant(index);
        }

        PushValue::String(string.to_owned())
    }
}

impl IntoIterator for Constants {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.strings.into_iter()
    }
}
