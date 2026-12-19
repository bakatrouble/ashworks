//! Stage 4 pass selection: the bounded set of selectable passes
//! (`OptimizePass`/`PassSelection`) and the bounded error for an
//! unrecognized name. Split from `passes` for the layout cap;
//! pass names still live in `passes::PASS_*`.

use super::const_branch::PASS_CONST_BRANCH;
use super::const_fold::PASS_CONST_FOLD;
use super::passes::{
    PASS_DEAD_CODE, PASS_JUMP_SIMPLIFICATION, PASS_NOP_REMOVAL, PASS_POOL_CLEANUP,
    PASS_TREE_SHAKING,
};
use super::pure_pop::PASS_PURE_POP;

/// One selectable stage 3+ pass. The variant order is the pipeline
/// order used by the fixpoint driver (tree-shaking, a file-level
/// pass, runs before the per-body fixpoint when selected).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OptimizePass {
    NopRemoval,
    /// Constant folding of literal int arithmetic/comparisons
    /// (see `super::const_fold`). Per-body like the stage 3
    /// passes, but never in `PassSelection::ALL` yet — explicit
    /// naming only, until differential evidence accrues.
    ConstFold,
    /// Constant-branch simplification: a literal push (or pair of
    /// literal int pushes) feeding `iftrue`/`iffalse`/comparison
    /// branches with a provable outcome (see
    /// `super::const_branch`). Likewise explicit naming only.
    ConstBranch,
    /// Pure-pop elimination: a provably effect-free producer
    /// (constant push / local load) immediately popped in the same
    /// reachable block (see `super::pure_pop`). Per-body like the
    /// stage 3 passes, but never in `PassSelection::ALL` yet —
    /// explicit naming only, until differential evidence accrues.
    PurePop,
    JumpSimplification,
    DeadCode,
    /// Stage 5 tree shaking: whole-file removal of provably
    /// unreachable classes/methods under the caller's explicit
    /// closed-world roots (see `super::treeshake`). Never part of
    /// `PassSelection::ALL`; selectable only by name.
    TreeShaking,
    /// Constant-pool cleanup: whole-file removal of unreferenced
    /// pool entries with full index remapping (see `super::pool`).
    /// Runs after the other passes; never in `PassSelection::ALL`.
    PoolCleanup,
}

impl OptimizePass {
    /// Every pass, in pipeline order (for name parsing/iteration;
    /// `PassSelection::ALL` deliberately remains the stage 3 set).
    pub const ALL: [Self; 8] = [
        Self::NopRemoval,
        Self::ConstFold,
        Self::ConstBranch,
        Self::PurePop,
        Self::JumpSimplification,
        Self::DeadCode,
        Self::TreeShaking,
        Self::PoolCleanup,
    ];

    /// Stable report/CLI name (`nop-removal`, …).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::NopRemoval => PASS_NOP_REMOVAL,
            Self::ConstFold => PASS_CONST_FOLD,
            Self::ConstBranch => PASS_CONST_BRANCH,
            Self::PurePop => PASS_PURE_POP,
            Self::JumpSimplification => PASS_JUMP_SIMPLIFICATION,
            Self::DeadCode => PASS_DEAD_CODE,
            Self::TreeShaking => PASS_TREE_SHAKING,
            Self::PoolCleanup => PASS_POOL_CLEANUP,
        }
    }

    /// Parse a stable pass name. Unknown names are a bounded error,
    /// never silently ignored.
    pub fn parse(name: &str) -> Result<Self, UnknownOptimizePass> {
        Self::ALL
            .into_iter()
            .find(|pass| pass.name() == name)
            .ok_or_else(|| UnknownOptimizePass {
                name: name.to_string(),
            })
    }

    const fn bit(self) -> u8 {
        match self {
            Self::NopRemoval => 1,
            Self::JumpSimplification => 1 << 1,
            Self::DeadCode => 1 << 2,
            Self::TreeShaking => 1 << 3,
            Self::PoolCleanup => 1 << 4,
            Self::PurePop => 1 << 5,
            Self::ConstFold => 1 << 6,
            Self::ConstBranch => 1 << 7,
        }
    }
}

/// Bounded error for an unrecognized pass-selection name.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "unknown optimizer pass '{name}' (known: nop-removal, const-fold, const-branch, pure-pop, jump-simplification, dead-code, tree-shaking, pool-cleanup)"
)]
pub struct UnknownOptimizePass {
    /// The unrecognized name, verbatim (bounded by the caller's input).
    pub name: String,
}

/// Bounded set of passes to run. `ALL` is the default selection:
/// exactly the stage 3 per-body passes. Pure-pop, stage 5 tree
/// shaking (needs explicit closed-world roots) and pool cleanup
/// are deliberately excluded; select them by name
/// (`only`/`with`/`from_names`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PassSelection(u8);

impl Default for PassSelection {
    fn default() -> Self {
        Self::ALL
    }
}

impl PassSelection {
    /// No passes.
    pub const NONE: Self = Self(0);
    /// Every pass, in pipeline order.
    pub const ALL: Self = Self(0b111);

    /// Selection holding only `pass`.
    #[must_use]
    pub const fn only(pass: OptimizePass) -> Self {
        Self(pass.bit())
    }

    /// Selection plus `pass`.
    #[must_use]
    pub const fn with(self, pass: OptimizePass) -> Self {
        Self(self.0 | pass.bit())
    }

    /// Selection minus `pass`.
    #[must_use]
    pub const fn without(self, pass: OptimizePass) -> Self {
        Self(self.0 & !pass.bit())
    }

    /// Union with another selection.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub const fn contains(self, pass: OptimizePass) -> bool {
        self.0 & pass.bit() != 0
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Selected passes in pipeline order.
    pub fn iter(self) -> impl Iterator<Item = OptimizePass> {
        OptimizePass::ALL
            .into_iter()
            .filter(move |pass| self.contains(*pass))
    }

    /// Stable names of the selected passes, in pipeline order.
    #[must_use]
    pub fn names(self) -> Vec<&'static str> {
        self.iter().map(OptimizePass::name).collect()
    }

    /// Parse stable names into a selection. The first unknown name is
    /// a bounded error; duplicates collapse.
    pub fn from_names(names: &[&str]) -> Result<Self, UnknownOptimizePass> {
        let mut selection = Self::NONE;
        for name in names {
            selection.0 |= OptimizePass::parse(name)?.bit();
        }
        Ok(selection)
    }
}
