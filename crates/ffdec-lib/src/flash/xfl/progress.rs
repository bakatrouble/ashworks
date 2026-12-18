// SPDX-License-Identifier: LGPL-3.0-or-later
//! XFL conversion progress reporting
//! (FLEX-270): a small callback interface the
//! converter calls at phase boundaries and, per
//! converted symbol, from pool workers. The
//! library stays free of UI dependencies: the
//! CLI implements the sink with atomic counters
//! polled by its own ticker thread, so reporting
//! never serializes the conversion pool (the
//! per-symbol hook is one atomic increment in
//! the sink, and sinks must stay lock-free on
//! that path).

/// Conversion phases in execution order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XflPhase {
    /// SWF load (reported by the CLI caller).
    Load,
    /// Converter construction + font conversion.
    Fonts,
    /// Media conversion.
    Media,
    /// Library symbol conversion (per-symbol
    /// progress via `symbols_total` /
    /// `symbol_completed`).
    Symbols,
    /// Main-timeline conversion.
    Timelines,
    /// Whole-SWF script-pack export collected
    /// into the package.
    Scripts,
    /// Package writing (reported by the export
    /// entry point).
    Writing,
    /// Conversion finished.
    Done,
}

impl XflPhase {
    /// All phases in execution order.
    pub const ALL: [Self; 8] = [
        Self::Load,
        Self::Fonts,
        Self::Media,
        Self::Symbols,
        Self::Timelines,
        Self::Scripts,
        Self::Writing,
        Self::Done,
    ];

    /// Short user-facing label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Load => "loading SWF",
            Self::Fonts => "converting fonts",
            Self::Media => "converting media",
            Self::Symbols => "converting symbols",
            Self::Timelines => "converting timelines",
            Self::Scripts => "exporting scripts",
            Self::Writing => "writing project",
            Self::Done => "done",
        }
    }

    /// Stable numeric id (for atomic storage in
    /// sink implementations).
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Load => 0,
            Self::Fonts => 1,
            Self::Media => 2,
            Self::Symbols => 3,
            Self::Timelines => 4,
            Self::Scripts => 5,
            Self::Writing => 6,
            Self::Done => 7,
        }
    }

    /// Phase for a numeric code (unknown codes
    /// clamp to `Done`).
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Load,
            1 => Self::Fonts,
            2 => Self::Media,
            3 => Self::Symbols,
            4 => Self::Timelines,
            5 => Self::Scripts,
            6 => Self::Writing,
            _ => Self::Done,
        }
    }
}

/// Progress sink for XFL conversion. Implementations
/// must be cheap and lock-free on the per-symbol
/// path (`symbol_completed` runs on pool workers);
/// phase calls are infrequent and may record
/// timestamps.
pub trait XflProgressSink: Send + Sync {
    /// Enter a new phase.
    fn phase(&self, phase: XflPhase) {
        let _ = phase;
    }

    /// Total symbol-conversion work items (called
    /// once when the symbols phase starts).
    fn symbols_total(&self, total: usize) {
        let _ = total;
    }

    /// One symbol-conversion work item finished.
    /// Called from pool workers; implementations
    /// should be a single atomic increment.
    fn symbol_completed(&self) {}
}

/// Sink that discards every event (the default
/// when no progress display is requested).
#[derive(Debug, Default)]
pub struct NoopProgressSink;

impl XflProgressSink for NoopProgressSink {}
