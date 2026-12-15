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
