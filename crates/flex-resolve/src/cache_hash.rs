//! Stable FNV-1a 64-bit hashing (extracted from
//! `flex-compiler-core`'s `cache_hash` in the FLEX-289 split; the
//! unit-fingerprint consumers stay in the driver crate).

/// Stable FNV-1a 64-bit hasher (the std hasher is keyed per process,
/// so it cannot fingerprint across runs).
#[derive(Debug, Clone)]
pub struct Hash64 {
    state: u64,
}

impl Hash64 {
    #[must_use]
    pub fn new(domain: &str) -> Self {
        let mut hash = Hash64 {
            state: 0xcbf2_9ce4_8422_2325,
        };
        hash.feed(domain.as_bytes());
        hash
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// Length-framed feed: field boundaries can never alias.
    pub fn framed(&mut self, bytes: &[u8]) {
        self.feed(&u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_le_bytes());
        self.feed(bytes);
    }

    pub fn text(&mut self, value: &str) {
        self.framed(value.as_bytes());
    }

    pub fn opt_text(&mut self, value: Option<&String>) {
        match value {
            Some(text) => {
                self.feed(&[1]);
                self.text(text);
            }
            None => self.feed(&[0]),
        }
    }

    pub fn boolean(&mut self, value: bool) {
        self.feed(&[u8::from(value)]);
    }

    pub fn count(&mut self, value: u64) {
        self.feed(&value.to_le_bytes());
    }

    pub fn texts<'a>(&mut self, values: impl Iterator<Item = &'a str>) {
        let mut sorted: Vec<&str> = values.collect();
        sorted.sort_unstable();
        self.count(u64::try_from(sorted.len()).unwrap_or(u64::MAX));
        for value in sorted {
            self.text(value);
        }
    }

    #[must_use]
    pub fn finish(self) -> u64 {
        self.state
    }
}
