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
            pure_pops_removed: 0,
            classes_removed: 0,
            methods_removed: 0,
            pool_entries_removed: 0,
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
    /// Pure producer + `pop` pairs removed by pure-pop elimination
    /// (verified/emitted bodies only; two instructions per pair).
    pub pure_pops_removed: u32,
    /// Classes removed by tree shaking (stage 5; verified/emitted only).
    pub classes_removed: u32,
    /// Methods removed by the tree-shaking cascade (stage 5).
    pub methods_removed: u32,
    /// Constant-pool entries removed by pool cleanup (verified and
    /// emitted only; index 0 dummies never counted).
    pub pool_entries_removed: u32,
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
            + self.pure_pops_removed
            + self.classes_removed
            + self.pool_entries_removed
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
    /// Pure producer + `pop` pairs removed by pure-pop elimination
    /// (only counted when the transformed body verified and was
    /// emitted). Always `0` when the pass was not selected.
    pub pure_pops_removed: u32,
    /// Classes removed by tree shaking (stage 5; only counted when
    /// the shaken file verified and was emitted). Always `0` on the
    /// `OptimizeConfig` path (no closed-world roots there).
    pub classes_removed: u32,
    /// Methods removed by the tree-shaking cascade (stage 5).
    pub methods_removed: u32,
    /// Constant-pool entries removed by pool cleanup (only counted
    /// when the cleaned file verified and was emitted). Always `0`
    /// when the pass was not selected.
    pub pool_entries_removed: u32,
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
        const P: &str = super::passes::PASS_POOL_CLEANUP;
        const PP: &str = super::pure_pop::PASS_PURE_POP;
        let bits = u8::from(self.nops_removed > 0)
            | u8::from(self.jumps_threaded > 0 || self.jumps_removed > 0) << 1
            | u8::from(self.dead_removed > 0) << 2
            | u8::from(self.classes_removed > 0) << 3
            | u8::from(self.pool_entries_removed > 0) << 4
            | u8::from(self.pure_pops_removed > 0) << 5;
        match bits {
            0 => &[],
            1 => &[N],
            2 => &[J],
            3 => &[N, J],
            4 => &[D],
            5 => &[N, D],
            6 => &[J, D],
            7 => &[N, J, D],
            8 => &[T],
            9 => &[N, T],
            10 => &[J, T],
            11 => &[N, J, T],
            12 => &[D, T],
            13 => &[N, D, T],
            14 => &[J, D, T],
            15 => &[N, J, D, T],
            16 => &[P],
            17 => &[N, P],
            18 => &[J, P],
            19 => &[N, J, P],
            20 => &[D, P],
            21 => &[N, D, P],
            22 => &[J, D, P],
            23 => &[N, J, D, P],
            24 => &[T, P],
            25 => &[N, T, P],
            26 => &[J, T, P],
            27 => &[N, J, T, P],
            28 => &[D, T, P],
            29 => &[N, D, T, P],
            30 => &[J, D, T, P],
            31 => &[N, J, D, T, P],
            32 => &[PP],
            33 => &[N, PP],
            34 => &[J, PP],
            35 => &[N, J, PP],
            36 => &[D, PP],
            37 => &[N, D, PP],
            38 => &[J, D, PP],
            39 => &[N, J, D, PP],
            40 => &[PP, T],
            41 => &[N, PP, T],
            42 => &[J, PP, T],
            43 => &[N, J, PP, T],
            44 => &[D, PP, T],
            45 => &[N, D, PP, T],
            46 => &[J, D, PP, T],
            47 => &[N, J, D, PP, T],
            48 => &[PP, P],
            49 => &[N, PP, P],
            50 => &[J, PP, P],
            51 => &[N, J, PP, P],
            52 => &[D, PP, P],
            53 => &[N, D, PP, P],
            54 => &[J, D, PP, P],
            55 => &[N, J, D, PP, P],
            56 => &[PP, T, P],
            57 => &[N, PP, T, P],
            58 => &[J, PP, T, P],
            59 => &[N, J, PP, T, P],
            60 => &[D, PP, T, P],
            61 => &[N, D, PP, T, P],
            62 => &[J, D, PP, T, P],
            63..=255 => &[N, J, D, PP, T, P],
        }
    }
}
