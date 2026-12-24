// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.helpers.ByteArrayRange`
//! (shared byte array + window). The Java-held
//! `byte[]` ports as `Arc<[u8]>` so ranges share
//! the backing array like upstream; `Arc` (not
//! `Rc`) keeps ranges `Send`/`Sync`, which the
//! parallel tag-resolution seam needs
//! to move tag payload windows across workers.

use std::sync::Arc;

/// Hex-string parse failure (Java
/// `NumberFormatException` from `Integer.parseInt`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HexStringError {
    /// A two-digit chunk is not valid hex (odd
    /// trailing nibble chunks are skipped, as upstream).
    #[error("invalid hex byte: {pair:?}")]
    InvalidByte {
        /// The offending two-character chunk.
        pair: String,
    },
}

/// Byte array range (Java `ByteArrayRange`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteArrayRange {
    /// Backing array (Java `array`).
    array: Arc<[u8]>,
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
            array: Arc::from([] as [u8; 0]),
            pos: 0,
            length: 0,
        }
    }

    /// Whole-array range (Java `(byte[])` constructor).
    #[must_use]
    pub fn new(array: Arc<[u8]>) -> Self {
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
    pub const fn range(array: Arc<[u8]>, pos: usize, length: usize) -> Self {
        Self { array, pos, length }
    }

    /// Hex-string constructor (Java `(String)`): malformed
    /// hex is a typed
    /// [`HexStringError`] where Java throws
    /// `NumberFormatException`. Odd trailing nibbles
    /// are skipped, as upstream.
    pub fn from_hex_string(hex_string: &str) -> Result<Self, HexStringError> {
        let mut array: Vec<u8> = Vec::new();
        for chunk in hex_string.as_bytes().chunks(2) {
            if chunk.len() == 2 {
                let pair = core::str::from_utf8(chunk).unwrap_or("");
                let value =
                    u8::from_str_radix(pair, 16).map_err(|_| HexStringError::InvalidByte {
                        pair: pair.to_string(),
                    })?;
                array.push(value);
            }
        }
        Ok(Self::new(Arc::from(array)))
    }

    /// Backing array (Java `getArray`).
    #[must_use]
    pub fn get_array(&self) -> &[u8] {
        &self.array
    }

    /// Shared backing array handle (Java array
    /// reference semantics for windowed readers).
    #[must_use]
    pub fn array_arc(&self) -> Arc<[u8]> {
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

    /// Window bytes (Java `getRangeData`); windows
    /// formed from unvalidated offsets clamp to the
    /// backing array instead of panicking.
    #[must_use]
    pub fn get_range_data(&self) -> Vec<u8> {
        let start = self.pos.min(self.array.len());
        let end = start.saturating_add(self.length).min(self.array.len());
        self.array[start..end].to_vec()
    }

    /// Window-relative slice bytes (Java
    /// `getRangeData(pos, length)`), clamped like
    /// [`Self::get_range_data`].
    #[must_use]
    pub fn get_range_data_at(&self, pos: usize, length: usize) -> Vec<u8> {
        let start = self.pos.saturating_add(pos).min(self.array.len());
        let end = start.saturating_add(length).min(self.array.len());
        self.array[start..end].to_vec()
    }

    /// Sub-window sharing the array (Java
    /// `getSubRange`), clamped to the backing array.
    #[must_use]
    pub fn get_sub_range(&self, pos: usize, length: usize) -> Self {
        let start = self.pos.saturating_add(pos).min(self.array.len());
        Self {
            array: self.array.clone(),
            pos: start,
            length: length.min(self.array.len() - start),
        }
    }
}
