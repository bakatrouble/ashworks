//! Build progress reporting: a small callback
//! interface the driver calls at stage boundaries
//! and per generated unit. The library stays free
//! of UI dependencies: a CLI implements the sink
//! with atomic counters polled by its own ticker
//! thread, so reporting never serializes the
//! stage sweeps (the per-unit hook is one atomic
//! increment in the sink, and sinks must stay
//! lock-free on that path). Reporting is opt-in:
//! with no sink attached every hook is a `None`
//! check and the compile is untouched.

use crate::{Driver, Stage};

/// Build phases in execution order, coarse-grained
/// over the per-unit [`Stage`] sweep: discovery
/// (root staging) and link/write live in the
/// caller (`ash-compiler` orchestration), the
/// middle three are reported by the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildPhase {
    /// Source discovery / staging.
    Discovering,
    /// Preprocess + parse stages.
    Parsing,
    /// Analyze + resolve stages.
    Semantics,
    /// Generate + postprocess stages.
    Codegen,
    /// Movie/library linking.
    Linking,
    /// Output writing.
    Writing,
    /// Compile finished.
    Done,
}

impl BuildPhase {
    /// All phases in execution order.
    pub const ALL: [Self; 7] = [
        Self::Discovering,
        Self::Parsing,
        Self::Semantics,
        Self::Codegen,
        Self::Linking,
        Self::Writing,
        Self::Done,
    ];

    /// Short user-facing label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Discovering => "discovering sources",
            Self::Parsing => "parsing",
            Self::Semantics => "semantics",
            Self::Codegen => "generating code",
            Self::Linking => "linking",
            Self::Writing => "writing output",
            Self::Done => "done",
        }
    }

    /// Stable numeric id (for atomic storage in
    /// sink implementations).
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Discovering => 0,
            Self::Parsing => 1,
            Self::Semantics => 2,
            Self::Codegen => 3,
            Self::Linking => 4,
            Self::Writing => 5,
            Self::Done => 6,
        }
    }

    /// Phase for a numeric code (unknown codes
    /// clamp to `Done`).
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Discovering,
            1 => Self::Parsing,
            2 => Self::Semantics,
            3 => Self::Codegen,
            4 => Self::Linking,
            5 => Self::Writing,
            _ => Self::Done,
        }
    }
}

/// Coarse build phase for one per-unit driver
/// stage.
#[must_use]
pub const fn phase_for_stage(stage: Stage) -> BuildPhase {
    match stage {
        Stage::Preprocess | Stage::Parse1 | Stage::Parse2 => BuildPhase::Parsing,
        Stage::Analyze1
        | Stage::Analyze2
        | Stage::Analyze3
        | Stage::Analyze4
        | Stage::ResolveInheritance
        | Stage::ResolveNamespace
        | Stage::ResolveType
        | Stage::ResolveExpression => BuildPhase::Semantics,
        Stage::Generate | Stage::Postprocess => BuildPhase::Codegen,
    }
}

/// Progress sink for one compile. Implementations
/// must be cheap and lock-free on the per-unit
/// path (`unit_generated` runs at every unit's
/// generate completion, from serial apply loops
/// and pool workers alike — every completion site
/// funnels through `Driver::mark_source`); phase
/// calls are per-stage-entry and may record
/// timestamps.
pub trait BuildProgressSink: Send + Sync {
    /// Enter a new phase.
    fn phase(&self, phase: BuildPhase) {
        let _ = phase;
    }

    /// Total compilation units expected to
    /// generate (called when the unit list is
    /// known and again whenever a batch grows it:
    /// later totals supersede earlier ones and
    /// never shrink within one compile).
    fn units_total(&self, total: usize) {
        let _ = total;
    }

    /// One unit finished its generate stage.
    /// Called from apply loops and pool workers;
    /// implementations should be a single atomic
    /// increment.
    fn unit_generated(&self) {}
}

/// Sink that discards every event (the default
/// when no progress display is requested).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopBuildProgressSink;

impl BuildProgressSink for NoopBuildProgressSink {}

impl Driver<'_> {
    /// Attach a progress sink: phase transitions at stage
    /// completions, the unit total when the unit list is
    /// known, and one event per generated unit. The sink
    /// must stay lock-free on the per-unit path.
    #[must_use]
    pub fn with_progress(mut self, progress: std::sync::Arc<dyn BuildProgressSink>) -> Self {
        self.progress = Some(progress);
        self
    }

    /// [`Self::with_progress`] with an optional sink
    /// (`None` keeps the driver silent).
    #[must_use]
    pub fn with_progress_opt(
        self,
        progress: Option<std::sync::Arc<dyn BuildProgressSink>>,
    ) -> Self {
        match progress {
            Some(progress) => self.with_progress(progress),
            None => self,
        }
    }

    /// Report one completed unit stage to the sink (phase
    /// entry + the generate count). Every stage completion
    /// site funnels through `Driver::mark_source`, serial
    /// and parallel paths alike.
    pub(crate) fn report_stage(&self, stage: Stage) {
        if let Some(sink) = &self.progress {
            sink.phase(phase_for_stage(stage));
            if stage == Stage::Generate {
                sink.unit_generated();
            }
        }
    }

    /// Report the current unit-list length as the generate
    /// total (supersedes earlier totals as batches grow).
    pub(crate) fn report_units_total(&self, total: usize) {
        if let Some(sink) = &self.progress {
            sink.units_total(total);
        }
    }

    /// Compile-entry report: discovery is over once
    /// extensions ran; the root count is the first
    /// generate total (batches supersede it as PreLink
    /// pulls more sources in).
    pub(crate) fn report_compile_start(&self, roots: usize) {
        if let Some(sink) = &self.progress {
            sink.phase(BuildPhase::Discovering);
            sink.units_total(roots);
        }
    }
}
