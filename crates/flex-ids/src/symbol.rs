//! `Symbol`: a 4-byte interned string backed by one process-wide
//! append-only interner (design `docs/workflow/design-ids-visitor-facts.md`
//! section 2.1, option A, user decision).
//!
//! The interner never frees strings: each distinct content is leaked
//! once (`Box::leak`) into the arena and lives for the process
//! lifetime, so a `Symbol` is `Copy` and resolves to `&'static str`
//! content with no handle plumbing. Memory growth is bounded by the
//! number of *distinct* interned strings, not by uses.
//!
//! Equality and hashing are by intern id (content-addressed: equal
//! content always receives the same id, so id equality and content
//! equality coincide). Ordering ([`Ord`]) is by *content*
//! (lexicographic), not by id, so sort order is independent of intern
//! order and therefore deterministic under parallel compilation.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::{LazyLock, RwLock};

/// Number of map shards. Sharding bounds lock contention when units
/// are parsed in parallel on a rayon pool.
const SHARDS: usize = 16;

/// Total leaked string bytes ever interned (content bytes only; the
/// arena reports its pointer table separately in [`arena_bytes`]).
static CONTENT_BYTES: AtomicUsize = AtomicUsize::new(0);

struct Interner {
    shards: Vec<RwLock<HashMap<&'static str, Symbol>>>,
    /// Append-only arena: `arena[id - 1]` is the content of `id`.
    /// Entries are leaked `&'static str`s, so copying one out under a
    /// read lock is sound for the process lifetime.
    arena: RwLock<Vec<&'static str>>,
}

static INTERNER: LazyLock<Interner> = LazyLock::new(|| Interner {
    shards: (0..SHARDS).map(|_| RwLock::new(HashMap::new())).collect(),
    arena: RwLock::new(Vec::new()),
});

fn interner() -> &'static Interner {
    &INTERNER
}

/// FNV-1a shard pick (deterministic; only a contention hint).
fn shard_of(text: &str) -> usize {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    usize::try_from(hash % u64::try_from(SHARDS).unwrap_or(1)).unwrap_or(0)
}

// Lock helpers recover from poisoning instead of panicking: the
// interner holds no invariants a panic mid-lock could corrupt beyond
// a possibly half-inserted entry, and a poisoned interner must not
// take down an otherwise healthy compilation.
fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A 4-byte interned string. `Symbol(0)` never exists: ids start at
/// 1, so [`Symbol::empty`] is an ordinary interned `""`.
///
/// Hashing is by *content* (delegating to `str`'s `Hash`), not by
/// intern id: equal content always has equal ids, so the two agree
/// on `Eq`, and content hashing is what makes
/// [`Borrow<str>`](Borrow) (and `HashMap<Symbol, _>::get(<str>)`)
/// sound — the borrowed form must hash exactly like the owned form.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Symbol(std::num::NonZeroU32);

impl Hash for Symbol {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl Symbol {
    /// Intern `text`, returning the process-wide canonical symbol for
    /// that content. Repeated calls with equal content return equal
    /// symbols.
    #[must_use]
    pub fn intern(text: &str) -> Self {
        let interner = interner();
        let shard = &interner.shards[shard_of(text)];
        if let Some(symbol) = read(shard).get(text) {
            return *symbol;
        }
        // Slow path. Lock order is arena -> shard (never reversed);
        // the fast path above takes only the shard read lock.
        let mut arena = write(&interner.arena);
        let mut shard = write(shard);
        if let Some(symbol) = shard.get(text) {
            return *symbol;
        }
        let leaked: &'static str = Box::leak(text.into());
        let id = u32::try_from(arena.len() + 1)
            .unwrap_or_else(|_| panic!("flex-ids: symbol table overflow"));
        let symbol = Symbol(
            std::num::NonZeroU32::new(id).unwrap_or_else(|| panic!("flex-ids: id 0 reserved")),
        );
        arena.push(leaked);
        shard.insert(leaked, symbol);
        drop(shard);
        drop(arena);
        CONTENT_BYTES.fetch_add(text.len(), AtomicOrdering::Relaxed);
        symbol
    }

    /// The interned empty string (`""`).
    #[must_use]
    pub fn empty() -> Self {
        Self::intern("")
    }

    /// Raw intern id (1-based). Equal content always has equal ids.
    #[must_use]
    pub const fn id(self) -> u32 {
        self.0.get()
    }

    /// The string content. The returned slice is `'static`: interned
    /// strings are leaked for the process lifetime.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        let arena = read(&interner().arena);
        let index = (self.0.get() - 1) as usize;
        arena
            .get(index)
            .copied()
            .unwrap_or_else(|| panic!("flex-ids: symbol id {index} out of range"))
    }

    /// Content length in bytes.
    #[must_use]
    pub fn len(self) -> usize {
        self.as_str().len()
    }

    /// Whether the content is empty.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.as_str().is_empty()
    }
}

impl Default for Symbol {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Symbol {
    // Derived-field look, but with content instead of the raw id so
    // test failures print names, not numbers. (The derived impl is
    // replaced by this manual one; docs above explain the tradeoff.)
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Symbol").field(&self.as_str()).finish()
    }
}

impl PartialOrd for Symbol {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Symbol {
    /// Lexicographic by content — deliberately not by intern id, so
    /// ordering does not depend on which thread interned first.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl PartialEq<str> for Symbol {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Symbol {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Symbol {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<&String> for Symbol {
    fn eq(&self, other: &&String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Symbol> for str {
    fn eq(&self, other: &Symbol) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<Symbol> for &str {
    fn eq(&self, other: &Symbol) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<Symbol> for String {
    fn eq(&self, other: &Symbol) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Symbol> for &String {
    fn eq(&self, other: &Symbol) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialOrd<str> for Symbol {
    fn partial_cmp(&self, other: &str) -> Option<std::cmp::Ordering> {
        Some(self.as_str().cmp(other))
    }
}

impl PartialOrd<&str> for Symbol {
    fn partial_cmp(&self, other: &&str) -> Option<std::cmp::Ordering> {
        Some(self.as_str().cmp(other))
    }
}

impl PartialOrd<String> for Symbol {
    fn partial_cmp(&self, other: &String) -> Option<std::cmp::Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl PartialOrd<Symbol> for str {
    fn partial_cmp(&self, other: &Symbol) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other.as_str()))
    }
}

/// `Symbol: Borrow<str>`: sound because hashing delegates to the
/// content `str` hash (see the type docs), so a `HashMap<Symbol, _>`
/// can be probed with a `&str` key.
impl Borrow<str> for Symbol {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Symbol {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// Deref to the content, so `str` methods (`starts_with`, `split`,
/// indexing, coercion to `&str`) read directly on a `Symbol` without
/// an `.as_str()` at every call site.
impl Deref for Symbol {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl From<&str> for Symbol {
    fn from(text: &str) -> Self {
        Self::intern(text)
    }
}

impl From<String> for Symbol {
    fn from(text: String) -> Self {
        Self::intern(&text)
    }
}

impl From<&String> for Symbol {
    fn from(text: &String) -> Self {
        Self::intern(text)
    }
}

impl From<Symbol> for String {
    fn from(symbol: Symbol) -> Self {
        symbol.as_str().to_string()
    }
}

impl From<&Symbol> for String {
    fn from(symbol: &Symbol) -> Self {
        symbol.as_str().to_string()
    }
}

/// Number of distinct interned strings in this process so far.
/// Test/debug hook for the S0 corpus measurement (design section 6,
/// step S0): pair it with [`arena_bytes`] around a compilation.
#[must_use]
pub fn distinct_count() -> usize {
    read(&interner().arena).len()
}

/// Estimated arena size in bytes: leaked content bytes plus the
/// arena pointer table (`distinct * size_of::<&str>()`, capacity
/// slack excluded). This excludes shard-map overhead.
#[must_use]
pub fn arena_bytes() -> usize {
    let count = distinct_count();
    CONTENT_BYTES.load(AtomicOrdering::Relaxed) + count * size_of::<&'static str>()
}
