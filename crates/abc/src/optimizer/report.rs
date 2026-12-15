//! Stage 4 reporting types: requested-vs-effective outcome,
//! effective mode, and bounded skip reasons (see
//! `docs/workflow/optimizer-stage4.md`). Split from `mod` for
//! the layout cap.
//!
//! [`OptimizeConfig::optimize_reported`]: super::OptimizeConfig::optimize_reported
//! [`OptimizeReport::outcome`]: super::OptimizeReport::outcome

/// What one [`super::OptimizeConfig::optimize_reported`] call did (stage 4:
/// requested-vs-effective truthfulness).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptimizeOutcome {
    /// Not requested (`enabled: false`): bytes passed through.
    NotRequested,
    /// Requested, ran, and at least one transformation survived
    /// emit+verify into the returned bytes.
    Applied,
    /// Requested, ran and verified, but no pass transformed anything:
    /// returned bytes are the original input bytes.
    RanUnchanged,
    /// Requested but unavailable (empty selection or unsupported
    /// input): returned bytes are the original input bytes and
    /// `skipped` names the reason. Never presented as success.
    Unavailable,
}

/// Effective mode derived from [`super::OptimizeReport::outcome`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectiveMode {
    Off,
    On,
    Unavailable,
}

/// Closed-world root supply for the stage 5 tree-shaking pass
/// (stage 5b: SWF/movie reachability roots plumbed through the
/// opt-in path; see `docs/workflow/optimizer-stage5b.md`).
///
/// This is both the input to
/// [`super::OptimizeConfig::optimize_reported_with_roots`] /
/// `super::file::optimize_abc_with_root_set` and the root-source
/// record on [`super::OptimizeReport`]: the report states
/// truthfully whether roots were passed to the optimizer
/// (`Closed`), could not be proven (`Unknown`/`NotClosed`), or
/// tree shaking was never selected (`NotSelected`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TreeShakeRoots {
    /// Tree shaking is not selected (or the optimizer is off).
    NotSelected,
    /// No closed-world roots are known: tree shaking is skipped
    /// with the stage 5 `SKIP_NO_ROOTS` reason, never guessed.
    #[default]
    Unknown,
    /// The caller/movie asserts this closed set of qualified
    /// class names is the complete external reachability set for
    /// the ABC (SWF document class, `SymbolClass`/`ExportAssets`
    /// bindings, …). Stage 5 hazard blocks still apply.
    Closed(Vec<String>),
    /// The movie/ABC shape is provably not a closed world, so no
    /// roots are passed; the bounded reason (a
    /// `reach::SKIP_NOT_CLOSED_*` constant) is recorded as the
    /// tree-shaking skip.
    NotClosed(&'static str),
}

/// One bounded reason a requested pass/body did not transform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptimizeSkip {
    /// A selected pass declined a body (reason from the rewrite
    /// engine, a fixed bounded set of strings).
    PassSkipped {
        /// Stable name of the pass that skipped.
        pass: &'static str,
        /// Why it skipped.
        reason: &'static str,
    },
    /// A body's transformed candidate failed emit/verify (or a pass
    /// errored); the body was emitted untransformed.
    CandidateRejected {
        /// Index of the body in the file's body table.
        body: usize,
        /// Bounded error text from emit/verify/decode.
        reason: String,
    },
    /// The whole input is unsupported by the IR (decode or identity
    /// emit failure); no optimization ran at all.
    UnsupportedInput {
        /// Bounded error text.
        reason: String,
    },
    /// Enabled with an empty pass selection: nothing could run.
    NoPassesSelected,
}

impl std::fmt::Display for OptimizeSkip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PassSkipped { pass, reason } => write!(f, "{pass} skipped: {reason}"),
            Self::CandidateRejected { body, reason } => {
                write!(f, "body {body} candidate rejected: {reason}")
            }
            Self::UnsupportedInput { reason } => write!(f, "unsupported input: {reason}"),
            Self::NoPassesSelected => write!(f, "no passes selected"),
        }
    }
}

impl Default for OptimizeStats {
    fn default() -> Self {
        Self {
            bodies: 0,
            transformed_bodies: 0,
            skipped_bodies: 0,
            nops_removed: 0,
            jumps_threaded: 0,
            jumps_removed: 0,
            dead_removed: 0,
            classes_removed: 0,
            methods_removed: 0,
            tree_shaking_roots: TreeShakeRoots::NotSelected,
            // Not `PassSelection::default()` (`ALL`): nothing has run.
            ran_passes: super::selection::PassSelection::NONE,
            skips: Vec::new(),
        }
    }
}

/// Aggregate stage 3 outcome for one file (see [`super::OptimizeReport`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptimizeStats {
    pub bodies: u32,
    /// Bodies whose transformed IR was emitted (verified).
    pub transformed_bodies: u32,
    /// Bodies where a pass skipped or a transformed candidate fell
    /// back to the pre-pass IR.
    pub skipped_bodies: u32,
    pub nops_removed: u32,
    pub jumps_threaded: u32,
    pub jumps_removed: u32,
    pub dead_removed: u32,
    /// Classes removed by tree shaking (stage 5; verified/emitted only).
    pub classes_removed: u32,
    /// Methods removed by the tree-shaking cascade (stage 5).
    pub methods_removed: u32,
    /// Root supply actually used for tree shaking (stage 5b):
    /// `NotSelected` when the pass was not selected, otherwise the
    /// `Closed`/`Unknown`/`NotClosed` input (a `Closed` set is
    /// recorded even when a stage 5 hazard then blocks removal).
    pub tree_shaking_roots: TreeShakeRoots,
    /// Selected passes that ran to completion on at least one body.
    pub ran_passes: super::selection::PassSelection,
    /// Distinct skip reasons (bounded by `MAX_REPORTED_SKIPS`).
    pub skips: Vec<super::OptimizeSkip>,
}

impl OptimizeStats {
    /// Record a skip reason unless already present or the report cap
    /// is reached (the caller still bumps `skipped_bodies`).
    pub(super) fn record_skip(&mut self, skip: super::OptimizeSkip) {
        if self.skips.len() < super::file::MAX_REPORTED_SKIPS && !self.skips.contains(&skip) {
            self.skips.push(skip);
        }
    }
}

impl OptimizeStats {
    #[must_use]
    pub fn any_change(&self) -> bool {
        self.nops_removed
            + self.jumps_threaded
            + self.jumps_removed
            + self.dead_removed
            + self.classes_removed
            > 0
    }
}

/// Outcome record for [`super::OptimizeConfig::optimize_reported`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptimizeReport {
    /// The caller explicitly opted in (`enabled: true`).
    pub requested: bool,
    /// Stage 4 outcome (see [`OptimizeOutcome`]); `Unavailable` is
    /// never a success claim.
    pub outcome: OptimizeOutcome,
    /// Selected pass names in pipeline order (empty when not
    /// requested).
    pub selected_passes: Vec<&'static str>,
    /// Selected passes that ran to completion on at least one body,
    /// in pipeline order (empty when nothing ran).
    pub executed_passes: Vec<&'static str>,
    /// Bounded distinct skip reasons (see [`OptimizeSkip`]; capped
    /// in `super::file::MAX_REPORTED_SKIPS`, counters stay exact).
    pub skipped: Vec<OptimizeSkip>,
    /// True only when at least one pass transformation survived
    /// emit+verify into the returned bytes.
    pub applied_transforms: bool,
    /// Method bodies carried through the IR (`0` when pass-through
    /// or unavailable).
    pub bodies: usize,
    /// Bodies whose transformed IR was emitted (verified).
    pub transformed_bodies: usize,
    /// Bodies where a pass skipped or a transformed candidate fell
    /// back to the untransformed IR.
    pub skipped_bodies: usize,
    /// `nop` instructions removed (verified, emitted bodies only).
    pub nops_removed: u32,
    /// Branch/switch targets retargeted through jump chains.
    pub jumps_threaded: u32,
    /// Unconditional jump-to-next instructions removed.
    pub jumps_removed: u32,
    /// Unreachable instructions removed.
    pub dead_removed: u32,
    /// Classes removed by tree shaking (stage 5; only counted when
    /// the shaken file verified and was emitted). Always `0` on the
    /// `OptimizeConfig` path (no closed-world roots there).
    pub classes_removed: u32,
    /// Methods removed by the tree-shaking cascade (stage 5).
    pub methods_removed: u32,
    /// Tree-shaking root supply actually used (stage 5b):
    /// `NotSelected` when tree shaking was not selected/the
    /// optimizer was off, otherwise the `Closed`/`Unknown`/
    /// `NotClosed` supply mirrored from the run — a `Closed` set
    /// is recorded even when a hazard then blocks removal.
    pub tree_shaking_roots: TreeShakeRoots,
    pub bytes_in: usize,
    pub bytes_out: usize,
}

impl OptimizeReport {
    /// Effective mode: `Off` (not requested), `On` (the optimizer
    /// ran — with or without changes), or `Unavailable` (requested
    /// but could not run; see `skipped`).
    #[must_use]
    pub fn effective_mode(&self) -> EffectiveMode {
        match self.outcome {
            OptimizeOutcome::NotRequested => EffectiveMode::Off,
            OptimizeOutcome::Applied | OptimizeOutcome::RanUnchanged => EffectiveMode::On,
            OptimizeOutcome::Unavailable => EffectiveMode::Unavailable,
        }
    }

    /// Output size minus input size: negative when the output shrank.
    /// Quality signal only, never a correctness claim.
    #[must_use]
    pub fn size_delta(&self) -> i64 {
        i64::try_from(self.bytes_out).unwrap_or(i64::MAX)
            - i64::try_from(self.bytes_in).unwrap_or(i64::MAX)
    }

    /// Names of passes that contributed at least one verified
    /// transformation, in pipeline order.
    #[must_use]
    pub fn applied_pass_names(&self) -> &'static [&'static str] {
        const N: &str = super::passes::PASS_NOP_REMOVAL;
        const J: &str = super::passes::PASS_JUMP_SIMPLIFICATION;
        const D: &str = super::passes::PASS_DEAD_CODE;
        const T: &str = super::passes::PASS_TREE_SHAKING;
        match (
            self.nops_removed > 0,
            self.jumps_threaded > 0 || self.jumps_removed > 0,
            self.dead_removed > 0,
            self.classes_removed > 0,
        ) {
            (false, false, false, false) => &[],
            (true, false, false, false) => &[N],
            (false, true, false, false) => &[J],
            (false, false, true, false) => &[D],
            (false, false, false, true) => &[T],
            (true, true, false, false) => &[N, J],
            (true, false, true, false) => &[N, D],
            (true, false, false, true) => &[N, T],
            (false, true, true, false) => &[J, D],
            (false, true, false, true) => &[J, T],
            (false, false, true, true) => &[D, T],
            (true, true, true, false) => &[N, J, D],
            (true, true, false, true) => &[N, J, T],
            (true, false, true, true) => &[N, D, T],
            (false, true, true, true) => &[J, D, T],
            (true, true, true, true) => &[N, J, D, T],
        }
    }
}
