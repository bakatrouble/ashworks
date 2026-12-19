//! Pool-cleanup analysis: compute the live constant-pool indices of
//! one ABC file and the remap that drops every unreferenced entry
//! (see `docs/workflow/optimizer-passes.md` § Pool cleanup).
//!
//! The analysis is deliberately conservative and whole-file: it
//! either returns a [`PoolPlan`] (old→new index maps per family plus
//! the removed-entry count) or declines the whole file with a bounded
//! [`PoolDecision::Skip`] reason. Callers apply the plan
//! all-or-nothing ([`super::pool_apply`]) and fall back to unchanged
//! bytes on any failure — a partial remap is never emitted.
//!
//! Live sites are every index-bearing operand the structured model
//! and the IR can enumerate: method signatures (return/params/name/
//! optional defaults/param names), metadata, instance/class/script/
//! body traits (names, slot/const types and default values),
//! instance super/interfaces/protected namespace, body exception
//! type/variable multinames, and body instruction operands (via the
//! verifier table, cross-checked against `crate::operands`). Pool
//! entries then keep their own sub-references alive transitively
//! (namespace → string, ns-set → namespaces, multiname →
//! namespace/ns-set/string/multiname). Index 0 (the `undefined`
//! dummy) always maps to 0 and is never counted live or removed.

use crate::constant_pool::ConstantPool;
use crate::verify::tables::PoolKind;

/// Bounded whole-file skip reasons (stable strings for
/// `OptimizeSkip::PassSkipped` with pass `pool-cleanup`).
pub const SKIP_BODY_TABLE: &str = "pool-cleanup: body table mismatch";
/// An instruction opcode is absent from the verifier table (or the
/// verifier table and `crate::operands` disagree on its operand
/// shape): the operand cannot be proven pool-free or pool-typed.
pub const SKIP_SHAPE: &str = "pool-cleanup: opcode operand shape disagreement";
pub const SKIP_UNKNOWN_OPCODE: &str = "pool-cleanup: opcode not in verifier table";
/// `pushdecimal` (verifier `Decimal`): the IR refuses this opcode at
/// decode, so a body carrying it can never be enumerated here.
pub const SKIP_DECIMAL_OPCODE: &str = "pool-cleanup: pushdecimal operand unsupported";
pub const SKIP_BOUNDS: &str = "pool-cleanup: pool index out of bounds";
pub const SKIP_DEFAULT_KIND: &str = "pool-cleanup: unsupported default-value kind";
pub const SKIP_INCONSISTENT: &str = "pool-cleanup: inconsistent index fields";
pub const SKIP_NAMESPACE_KIND: &str = "pool-cleanup: unknown namespace kind";
pub const SKIP_INVALID_IR: &str = "pool-cleanup: invalid IR";

/// One constant-pool family. The discriminants index the fixed
/// eight-slot arrays in the live sets / [`PoolMaps`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Int = 0,
    Uint = 1,
    Double = 2,
    Decimal = 3,
    Str = 4,
    Ns = 5,
    NsSet = 6,
    Mn = 7,
}

impl Family {
    pub(crate) const ALL: [Self; 8] = [
        Self::Int,
        Self::Uint,
        Self::Double,
        Self::Decimal,
        Self::Str,
        Self::Ns,
        Self::NsSet,
        Self::Mn,
    ];

    pub(crate) const fn idx(self) -> usize {
        self as usize
    }

    pub(crate) const fn from_pool_kind(kind: PoolKind) -> Self {
        match kind {
            PoolKind::Int => Self::Int,
            PoolKind::Uint => Self::Uint,
            PoolKind::Double => Self::Double,
            PoolKind::Decimal => Self::Decimal,
            PoolKind::Str => Self::Str,
            PoolKind::Namespace => Self::Ns,
            PoolKind::Multiname => Self::Mn,
        }
    }
}

pub(crate) fn pool_len(pool: &ConstantPool, family: Family) -> usize {
    match family {
        Family::Int => pool.ints.len(),
        Family::Uint => pool.uints.len(),
        Family::Double => pool.doubles.len(),
        Family::Decimal => pool.decimals.as_ref().map_or(0, Vec::len),
        Family::Str => pool.strings.len(),
        Family::Ns => pool.namespaces.len(),
        Family::NsSet => pool.ns_sets.len(),
        Family::Mn => pool.multinames.len(),
    }
}

/// Per-family old→new index maps (`None` = entry dropped; index 0
/// maps to 0 whenever the family vec is non-empty).
#[derive(Clone, Debug)]
pub struct PoolMaps {
    pub(crate) maps: [Vec<Option<u32>>; 8],
}

impl PoolMaps {
    pub(crate) fn get(&self, family: Family) -> &[Option<u32>] {
        &self.maps[family.idx()]
    }
}

/// A proven cleanup: remap every live reference through `maps` and
/// drop the `entries_removed` unreferenced entries. Duplicate-valued
/// entries are never merged — each live entry keeps its own slot.
#[derive(Clone, Debug)]
pub struct PoolPlan {
    pub entries_removed: u32,
    pub(crate) maps: PoolMaps,
}

/// Analysis outcome: cleanup plan, or a bounded whole-file skip.
#[derive(Clone, Debug)]
pub enum PoolDecision {
    Plan(PoolPlan),
    Skip(&'static str),
}
