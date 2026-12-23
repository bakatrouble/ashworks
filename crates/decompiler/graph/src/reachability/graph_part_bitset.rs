// SPDX-License-Identifier: LGPL-3.0-or-later
//! `PartBitSet`: minimal `java.util.BitSet` stand-in
//! for reachability sets (split of
//! `reachability_cache.rs`).
use ffdec_swf::numconv::wrap_usize_u32;

/// Minimal `java.util.BitSet` stand-in (set/get by index).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GraphPartBitSet {
    words: Vec<u64>,
}

impl GraphPartBitSet {
    /// Constructs an empty bit set (Java `new BitSet()`).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a bit (Java `BitSet.set`).
    pub fn set(&mut self, index: usize) {
        let word = index / 64;
        if self.words.len() <= word {
            self.words.resize(word + 1, 0);
        }
        self.words[word] |= 1u64 << (index % 64);
    }

    /// Number of backing words (cache budget accounting).
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.words.len()
    }

    /// Bits `0..len` set (Java `BitSet` fully-set range).
    #[must_use]
    pub fn all_set(len: usize) -> Self {
        let word_count = len.div_ceil(64);
        let mut words = vec![u64::MAX; word_count];
        if !len.is_multiple_of(64)
            && let Some(last) = words.last_mut()
        {
            *last = (1u64 << (len % 64)) - 1;
        }
        Self { words }
    }

    /// Intersection in place (Java `BitSet.and`); trailing
    /// zero words are trimmed so derived equality is logical.
    pub fn and_with(&mut self, other: &Self) {
        if self.words.len() < other.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        for (index, word) in self.words.iter_mut().enumerate() {
            *word &= other.words.get(index).copied().unwrap_or(0);
        }
        while self.words.last() == Some(&0) {
            self.words.pop();
        }
    }

    /// Union in place (Java `BitSet.or`); used by the
    /// transitive-closure DP.
    pub fn or_with(&mut self, other: &Self) {
        if self.words.len() < other.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        for (index, word) in self.words.iter_mut().enumerate() {
            *word |= other.words.get(index).copied().unwrap_or(0);
        }
    }

    /// Set-bit indices in order (slot-space translation
    /// between closure builds).
    pub fn iter_set_bits(&self) -> impl Iterator<Item = usize> + '_ {
        let words = &self.words;
        (0..words.len()).flat_map(move |word_index| {
            let mut word = words[word_index];
            std::iter::from_fn(move || {
                if word == 0 {
                    return None;
                }
                let bit = wrap_usize_u32(word.trailing_zeros());
                word &= word - 1;
                Some(word_index * 64 + bit)
            })
        })
    }

    /// Whether a bit is set (Java `BitSet.get`).
    #[must_use]
    pub fn get(&self, index: usize) -> bool {
        match self.words.get(index / 64) {
            Some(word) => word & (1u64 << (index % 64)) != 0,
            None => false,
        }
    }
}
