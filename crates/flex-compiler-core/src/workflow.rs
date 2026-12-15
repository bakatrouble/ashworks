//! Per-unit workflow bitflags (`CompilationUnit.workflow`).

use crate::Stage;

/// Bitflag workflow marker per compilation unit, mirroring
/// `CompilationUnit.workflow` (`preprocess`, `parse1`, … `generate` bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Workflow(u32);

impl Workflow {
    const PREPROCESS: u32 = 1 << 0;
    const PARSE1: u32 = 1 << 1;
    const PARSE2: u32 = 1 << 2;
    const ANALYZE1: u32 = 1 << 3;
    const ANALYZE2: u32 = 1 << 4;
    const ANALYZE3: u32 = 1 << 5;
    const ANALYZE4: u32 = 1 << 6;
    const GENERATE: u32 = 1 << 7;
    const POSTPROCESS: u32 = 1 << 8;
    const DONE: u32 = 1 << 9;
    /// `extraSources` (`CompilerAPI.java:244`, `1 << 16`): the
    /// `getExtraSources` pass already processed this unit.
    const EXTRA_SOURCES: u32 = 1 << 10;

    fn bit(stage: Stage) -> u32 {
        // Driver-side resolve steps ride on the preceding sub-compiler
        // stage's bit; they leave no separate mark in Java either.
        match stage {
            Stage::Preprocess => Self::PREPROCESS,
            Stage::Parse1 | Stage::ResolveInheritance => Self::PARSE1,
            Stage::Parse2 => Self::PARSE2,
            Stage::Analyze1 | Stage::ResolveNamespace => Self::ANALYZE1,
            Stage::Analyze2 | Stage::ResolveType | Stage::ResolveExpression => Self::ANALYZE2,
            Stage::Analyze3 => Self::ANALYZE3,
            Stage::Analyze4 => Self::ANALYZE4,
            Stage::Generate => Self::GENERATE,
            Stage::Postprocess => Self::POSTPROCESS,
        }
    }

    /// Ordered sub-compiler stages of one full pass.
    pub const ORDER: [Stage; 9] = [
        Stage::Preprocess,
        Stage::Parse1,
        Stage::Parse2,
        Stage::Analyze1,
        Stage::Analyze2,
        Stage::Analyze3,
        Stage::Analyze4,
        Stage::Generate,
        Stage::Postprocess,
    ];

    #[must_use]
    pub fn has(&self, stage: Stage) -> bool {
        self.0 & Self::bit(stage) != 0
    }

    pub fn set(&mut self, stage: Stage) {
        self.0 |= Self::bit(stage);
    }

    #[must_use]
    pub fn is_done(&self) -> bool {
        self.0 & Self::DONE != 0
    }

    pub fn mark_done(&mut self) {
        self.0 |= Self::DONE;
    }

    /// Whether `getExtraSources` already processed this unit
    /// (`(u.getWorkflow() & extraSources) != 0`, `CompilerAPI.java:4241`).
    #[must_use]
    pub fn has_extra_sources(&self) -> bool {
        self.0 & Self::EXTRA_SOURCES != 0
    }

    /// Record the `getExtraSources` visit (`u.setWorkflow(extraSources)`,
    /// `CompilerAPI.java:4366`).
    pub fn set_extra_sources(&mut self) {
        self.0 |= Self::EXTRA_SOURCES;
    }

    /// Next unfinished sub-compiler stage, if any.
    #[must_use]
    pub fn next_pending(&self) -> Option<Stage> {
        Self::ORDER.iter().copied().find(|s| !self.has(*s))
    }
}
