// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `TweenDetectionBudget.java`
//! (`flash/xfl/TweenDetectionBudget.java:29-83`):
//! deterministic search limits for one
//! exported layer. Java charges reads through
//! a tracking list view; the port charges
//! explicitly via [`TweenDetectionBudget::consume`]
//! at the same call sites (sample reads in the
//! tween fits).

/// Budget exhausted (Java `Exhausted`
/// runtime exception,
/// `TweenDetectionBudget.java:37-43`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetExhausted;

/// Deterministic tween-detection budget
/// (Java `TweenDetectionBudget`).
#[derive(Debug, Clone)]
pub struct TweenDetectionBudget {
    maximum_frame_span: i64,
    remaining: i64,
}

impl TweenDetectionBudget {
    /// Budget for quality and sample count
    /// (Java ctor,
    /// `TweenDetectionBudget.java:31-35`).
    #[must_use]
    pub fn new(quality: i32, sample_count: usize) -> Self {
        let quality = i64::from(quality);
        Self {
            maximum_frame_span: 3 + quality * quality / 10,
            remaining: 4096
                + i64::try_from(sample_count).unwrap_or(i64::MAX) * (32 + quality * quality),
        }
    }

    /// Maximum frame span (Java
    /// `maximumFrameSpan` field).
    #[must_use]
    pub const fn maximum_frame_span(&self) -> i64 {
        self.maximum_frame_span
    }

    /// Remaining work allowance.
    #[must_use]
    pub const fn remaining(&self) -> i64 {
        self.remaining
    }

    /// Charge work (Java `consume`,
    /// `TweenDetectionBudget.java:45-51`).
    ///
    /// # Errors
    /// [`BudgetExhausted`] when the charge
    /// exceeds the remaining allowance.
    pub fn consume(&mut self, work: i64) -> Result<(), BudgetExhausted> {
        if work > self.remaining {
            self.remaining = 0;
            return Err(BudgetExhausted);
        }
        self.remaining -= work;
        Ok(())
    }

    /// Whether the frame range fits the span
    /// budget (Java `includes`,
    /// `TweenDetectionBudget.java:53-55`).
    #[must_use]
    pub const fn includes(&self, first_frame: i64, last_frame: i64) -> bool {
        last_frame - first_frame <= self.maximum_frame_span
    }

    /// Last candidate index within the span
    /// budget via binary search over frame
    /// indices (Java `lastCandidate`,
    /// `TweenDetectionBudget.java:57-68`):
    /// `frame_indices[first..=last]` are the
    /// sample frame indices.
    #[must_use]
    pub fn last_candidate(
        &self,
        frame_indices: &[i64],
        mut first: usize,
        mut last: usize,
    ) -> usize {
        let first_frame = frame_indices[first];
        while first < last {
            let middle = first + (last - first).div_ceil(2);
            if self.includes(first_frame, frame_indices[middle]) {
                first = middle;
            } else {
                last = middle - 1;
            }
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_formulas_match_java() {
        // TweenDetectionBudget.java:31-35.
        let budget = TweenDetectionBudget::new(100, 10);
        assert_eq!(budget.maximum_frame_span(), 3 + 1000);
        assert_eq!(budget.remaining(), 4096 + 10 * (32 + 10000));
        let frames: Vec<i64> = (0..20).collect();
        assert_eq!(budget.last_candidate(&frames, 0, 19), 19);
        let small = TweenDetectionBudget::new(0, 0);
        assert_eq!(small.maximum_frame_span(), 3);
        assert_eq!(small.last_candidate(&frames, 0, 19), 3);
    }

    #[test]
    fn consume_exhausts() {
        let mut budget = TweenDetectionBudget::new(100, 0);
        assert_eq!(budget.consume(4096), Ok(()));
        assert_eq!(budget.consume(1), Err(BudgetExhausted));
        assert_eq!(budget.remaining(), 0);
    }
}
