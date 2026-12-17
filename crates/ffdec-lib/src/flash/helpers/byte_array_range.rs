// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.helpers.ByteArrayRange`
//! (shared byte array + window). The Java-held
//! `byte[]` ports as `Rc<[u8]>` so ranges share
//! the backing array like upstream.

use std::rc::Rc;

/// Byte array range (Java `ByteArrayRange`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteArrayRange {
    /// Backing array (Java `array`).
    array: Rc<[u8]>,
    /// Start offset (Java `pos`).
    pos: usize,
    /// Window length (Java `length`).
    length: usize,
}

impl ByteArrayRange {
    /// Empty range (Java `EMPTY`).
    #[must_use]
    pub fn empty() -> Self {
        Self {
            array: Rc::new([]),
            pos: 0,
            length: 0,
        }
    }

    /// Whole-array range (Java `(byte[])` constructor).
    #[must_use]
    pub fn new(array: Rc<[u8]>) -> Self {
        let length = array.len();
        Self {
            array,
            pos: 0,
            length,
        }
    }

    /// Window range (Java `(byte[], pos, length)`
    /// constructor).
    #[must_use]
    pub const fn range(array: Rc<[u8]>, pos: usize, length: usize) -> Self {
        Self { array, pos, length }
    }

    /// Hex-string constructor (Java `(String)`):
    /// panics on malformed hex like Java's
    /// `NumberFormatException`.
    #[must_use]
    #[allow(
        clippy::expect_used,
        reason = "Java Integer.parseInt throws NumberFormatException here; port panics as documented"
    )]
    pub fn from_hex_string(hex_string: &str) -> Self {
        let mut array: Vec<u8> = Vec::new();
        for chunk in hex_string.as_bytes().chunks(2) {
            if chunk.len() == 2 {
                let pair = core::str::from_utf8(chunk).unwrap_or("");
                let value = u8::from_str_radix(pair, 16).expect("invalid hex byte");
                array.push(value);
            }
        }
        Self::new(Rc::from(array))
    }

    /// Backing array (Java `getArray`).
    #[must_use]
    pub fn get_array(&self) -> &[u8] {
        &self.array
    }

    /// Shared backing array handle (Java array
    /// reference semantics for windowed readers).
    #[must_use]
    pub fn array_rc(&self) -> Rc<[u8]> {
        self.array.clone()
    }

    /// Start offset as `usize` (Java `pos`).
    #[must_use]
    pub const fn window_pos(&self) -> usize {
        self.pos
    }

    /// Window length as `usize` (Java `length`).
    #[must_use]
    pub const fn window_length(&self) -> usize {
        self.length
    }

    /// Start offset (Java `getPos`).
    #[must_use]
    pub fn get_pos(&self) -> i32 {
        i32::try_from(self.pos).unwrap_or(i32::MAX)
    }

    /// Window length (Java `getLength`).
    #[must_use]
    pub fn get_length(&self) -> i32 {
        i32::try_from(self.length).unwrap_or(i32::MAX)
    }

    /// Byte at window-relative index (Java `get`;
    /// panics out of range like Java).
    #[must_use]
    pub fn get(&self, index: usize) -> u8 {
        self.array[self.pos + index]
    }

    /// Window bytes (Java `getRangeData`).
    #[must_use]
    pub fn get_range_data(&self) -> Vec<u8> {
        self.array[self.pos..self.pos + self.length].to_vec()
    }

    /// Window-relative slice bytes (Java
    /// `getRangeData(pos, length)`).
    #[must_use]
    pub fn get_range_data_at(&self, pos: usize, length: usize) -> Vec<u8> {
        self.array[self.pos + pos..self.pos + pos + length].to_vec()
    }

    /// Sub-window sharing the array (Java
    /// `getSubRange`).
    #[must_use]
    pub fn get_sub_range(&self, pos: usize, length: usize) -> Self {
        Self {
            array: self.array.clone(),
            pos: self.pos + pos,
            length,
        }
    }
}
