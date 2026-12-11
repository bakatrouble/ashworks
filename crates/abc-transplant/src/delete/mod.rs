// SPDX-License-Identifier: LGPL-3.0-or-later
//! Script deletion with FFDec-compatible compaction.
//!
//! Mirrors `ScriptInfo.delete` + `ABC.pack` + `removeClass` + `removeMethod`
//! semantics, applied as precomputed index maps:
//! `new = old - #{deleted indices below old}` per axis. That is exactly
//! FFDec's ascending delete-with-`--` loop for pure deletions (each removal
//! decrements all higher refs — same net shift); doing it in one pass per
//! axis rewrites each operand once, so it valves *less* often on u30 width
//! boundaries than a literal sequential replay would. Divergence is confined
//! to cases FFDec would fix up and we would otherwise refuse.
//!
//! Deleted sets: doomed scripts vanish entirely; their classes are removed
//! (class axis remapped); their methods are removed too — script inits,
//! class iinit/cinit, trait-owned methods, plus the `newfunction` closure
//! targets of doomed bodies (mirrors `packMethods`' orphan-closure GC, but
//! unconditional: a target shared with surviving code trips the
//! `DanglingMethodRef` valve instead of being silently kept). Constant pool,
//! metadata tables are untouched; no pool merging of any kind.
//!
//! Safety valves (caller falls back to FFDec for the file): dangling refs
//! on either axis (FFDec leaves `==` refs dangling after removal; we refuse
//! instead — this also covers orphaned bodies, since doomed methods' bodies
//! are always removed), non-QName trait names, out-of-range indices,
//! version-gated numeric pool operands, ABC version mismatch.
//!
//! Notably NOT valves anymore: u30 width changes (both delete and merge
//! apply FFDec's setOperand branch/exception fixups exactly) and unknown
//! opcodes (the scan stops at the first one, FFDec parity).
//!
//! Vendored-semantics reference:
//! `ffdec-git/.../flash/abc/ABC.java` (`removeClass`,
//! `removeClassFromTraits`, `removeMethod`, `removeMethodFromTraits`,
//! `pack`, `packMethods`) and `.../abc/types/ScriptInfo.java` (`delete`),
//! `.../abc/types/MethodInfo.java` (`delete`), `.../traits/Traits.java`.

mod doom;
mod keys;
mod remove;
mod traits;

pub use keys::{fresh_classes, script_trait_keys, scripts_defining, shift, QNameKey};
pub use remove::delete_scripts_inner;

/// Transplant outcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransplantReport {
    /// App script indices removed.
    pub removed_scripts: usize,
    /// App class slots removed.
    pub removed_classes: usize,
    /// App method slots removed.
    pub removed_methods: usize,
}

#[derive(Debug)]
pub enum Valve {
    /// A class-indexed operand or TraitClass ref points outside the
    /// post-delete class table. FFDec leaves `==` refs dangling; we refuse.
    DanglingClassRef { value: u32 },
    /// Same on the method axis (code operands, trait method refs,
    /// `body.method`, script/instance/class init refs).
    DanglingMethodRef { value: u32 },
    /// A class defined by a non-QName multiname (never emitted by mxmlc).
    WeirdClassName,
    /// TraitClass / code operand indexes no class in the table.
    BadClassIndex { index: u32 },
    /// A method reference indexes no method in the table.
    BadMethodIndex { index: u32 },
    /// A fresh-ABC index has no merge-map entry (inconsistent input).
    BadFreshIndex { what: &'static str, value: u32 },
    /// ABC version mismatch between app and fresh (FFDec refuses to merge).
    VersionMismatch { app: (u16, u16), fresh: (u16, u16) },
    /// Version-gated numeric pool operand (decimal/float) in merged code:
    /// unrepresentable on 46.16.
    UnsupportedOperand { op: u8 },
    /// Verifier-lite failure: precise detail in the message.
    Verify { detail: String },
}

impl std::fmt::Display for Valve {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
