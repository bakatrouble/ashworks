// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sloppy-ABC structural warnings.
//!
//! AVM2 permits traits without explicit slot ids
//! (id 0 = auto-assigned by the runtime in trait
//! order), namespace sets with repeated entries,
//! and numeric `getslot`/`setslot` operands that
//! resolve only through that auto-assignment.
//! Such ABCs are runtime-valid, but the missing
//! explicit anchors make trait/slot association
//! fragile for tools. This scan reports those
//! shapes as structured warnings; it never
//! changes decompilation results (the CLI layers
//! aggregate counts / verbose lines on top).
//!
//! General structural rules only: nothing here
//! keys on class, file, or SWF names.

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

pub mod operands;
pub mod trait_scan;

pub use trait_scan::scan_abc;

/// Warning kind (stable CLI/report strings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SloppyWarningKind {
    /// Slot-bearing trait with slot id 0
    /// (auto-assigned by the runtime).
    AutoSlot,
    /// One trait list mixing explicit and
    /// auto-assigned slot ids.
    MixedSlotLinkage,
    /// A namespace set repeating one namespace
    /// pool index.
    DuplicateNsSet,
    /// `getslot`/`setslot` operand resolving to
    /// an auto-assigned slot.
    SlotOperandToAuto,
}

impl SloppyWarningKind {
    /// Stable kind string for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AutoSlot => "auto-slot",
            Self::MixedSlotLinkage => "mixed-slot-linkage",
            Self::DuplicateNsSet => "duplicate-ns-set",
            Self::SlotOperandToAuto => "slot-operand-to-auto",
        }
    }
}

/// Resolved slot list: (slot id, trait name, auto).
pub(crate) type ResolvedSlotList = Vec<(u32, String, bool)>;

/// One structured warning instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SloppyWarning {
    /// Warning kind.
    pub kind: SloppyWarningKind,
    /// Index of the owning ABC within the SWF.
    pub abc_index: usize,
    /// Owning class plain name, when resolvable.
    pub class_name: Option<String>,
    /// Structural context (trait/multiname/method
    /// indices and names; generically resolved).
    pub context: String,
    /// Human-readable detail.
    pub detail: String,
}

impl SloppyWarning {
    /// One-line verbose rendering
    /// (`warning[<kind>]: abc=<i> class=<name|-> ...`).
    #[must_use]
    pub fn format_line(&self) -> String {
        let class = self.class_name.as_deref().filter(|n| !n.is_empty());
        format!(
            "warning[{}]: abc={} class={} {} {}",
            self.kind.as_str(),
            self.abc_index,
            class.unwrap_or("-"),
            self.context,
            self.detail
        )
    }
}

pub(crate) fn plain_name(pool: &Avm2ConstantPool, name_index: u32) -> String {
    pool.multiname_get_name(
        i32::try_from(name_index).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    )
}
/// Scan several ABCs (index = position in slice).
#[must_use]
pub fn scan_abcs(abcs: &[Rc<Abc>]) -> Vec<SloppyWarning> {
    let mut out = Vec::new();
    for (index, abc) in abcs.iter().enumerate() {
        out.extend(scan_abc(abc, index));
    }
    out
}

/// Scan raw ABC byte blocks (undecodable blocks
/// are skipped: decode failures surface through
/// the verbs' own error paths).
#[must_use]
pub fn scan_abc_blocks(blocks: &[Vec<u8>]) -> Vec<SloppyWarning> {
    let mut out = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        if let Ok(abc) = ash_abc_core::structured::decode_abc(block) {
            out.extend(scan_abc(&abc, index));
        }
    }
    out
}
