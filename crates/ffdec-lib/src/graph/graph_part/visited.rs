// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `GraphPart.VisitedGraphParts`: visited set optimized
//! for regular parts (start is an instruction index). Pages of
//! end markers are allocated only when visited; synthetic parts
//! and duplicate starts fall back to full `(start, end)` equality
//! semantics (Java behavior preserved exactly).

use std::collections::HashSet;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::graph_part::{GraphPartRef, contains_part};

const MAX_INDEXED_STARTS: i32 = 1 << 16;
const PAGE_SHIFT: u32 = 8;
const PAGE_SIZE: i32 = 1 << PAGE_SHIFT;

/// Visited graph parts (Java `VisitedGraphParts`).
#[derive(Debug)]
pub struct VisitedGraphParts {
    indexed_starts: i32,
    end_by_start: Vec<Option<Vec<i32>>>,
    duplicate_starts: Option<HashSet<i64, FastBuildHasher>>,
    synthetic_parts: Option<Vec<GraphPartRef>>,
}

impl VisitedGraphParts {
    /// Constructs with an index bound from the code size (Java
    /// constructor); a negative size indexes nothing (Java would
    /// fail allocating; guarded here).
    #[must_use]
    pub fn new(code_size: i32) -> Self {
        let indexed_starts = code_size.clamp(0, MAX_INDEXED_STARTS);
        #[expect(
            clippy::cast_sign_loss,
            reason = "indexed_starts clamped to [0, 1<<16] above, non-negative by construction"
        )]
        let pages = ((indexed_starts + PAGE_SIZE - 1) >> PAGE_SHIFT) as usize;
        Self {
            indexed_starts,
            end_by_start: vec![None; pages],
            duplicate_starts: None,
            synthetic_parts: None,
        }
    }

    /// Whether the part was visited (Java `contains`).
    #[must_use]
    pub fn contains(&self, part: &GraphPartRef) -> bool {
        // Single borrow per probe (FLEX-252): walks call this
        // per node/edge.
        let (start, end, regular) = {
            let borrowed = part.borrow();
            (
                borrowed.start,
                borrowed.end,
                borrowed.start >= 0
                    && borrowed.start < self.indexed_starts
                    && borrowed.end >= 0
                    && borrowed.end < i32::MAX,
            )
        };
        if regular {
            let page = &self.end_by_start[(start.cast_unsigned() >> PAGE_SHIFT) as usize];
            let Some(page) = page else {
                return false;
            };
            #[expect(
                clippy::cast_sign_loss,
                reason = "start is a regular part start (>= 0) here"
            )]
            let stored_end = page[(start & (PAGE_SIZE - 1)) as usize];
            if stored_end == end + 1 {
                return true;
            }
            return stored_end != 0
                && self
                    .duplicate_starts
                    .as_ref()
                    .is_some_and(|dups| dups.contains(&Self::key(start, end)));
        }
        self.synthetic_parts
            .as_ref()
            .is_some_and(|parts| contains_part(parts, part))
    }

    /// Marks a part visited (Java `add`).
    pub fn add(&mut self, part: &GraphPartRef) {
        let (start, end, regular) = {
            let borrowed = part.borrow();
            (
                borrowed.start,
                borrowed.end,
                borrowed.start >= 0
                    && borrowed.start < self.indexed_starts
                    && borrowed.end >= 0
                    && borrowed.end < i32::MAX,
            )
        };
        if regular {
            let page_index = (start.cast_unsigned() >> PAGE_SHIFT) as usize;
            if self.end_by_start[page_index].is_none() {
                #[expect(
                    clippy::cast_possible_wrap,
                    clippy::cast_possible_truncation,
                    reason = "page_index bounded by indexed_starts <= 1<<16 pages"
                )]
                let remaining = self.indexed_starts - ((page_index as i32) << PAGE_SHIFT);
                let page_len = usize::try_from(remaining.clamp(0, PAGE_SIZE)).unwrap_or(0);
                self.end_by_start[page_index] = Some(vec![0; page_len]);
            }
            let Some(page) = self.end_by_start[page_index].as_mut() else {
                return;
            };
            let offset = usize::try_from(start & (PAGE_SIZE - 1)).unwrap_or(0);
            if page[offset] == 0 {
                page[offset] = end + 1;
            } else if page[offset] != end + 1 {
                self.duplicate_starts
                    .get_or_insert_with(HashSet::default)
                    .insert(Self::key(start, end));
            }
        } else {
            let parts = self.synthetic_parts.get_or_insert_with(Vec::new);
            if !contains_part(parts, part) {
                parts.push(part.clone());
            }
        }
    }

    fn key(start: i32, end: i32) -> i64 {
        (i64::from(start) << 32) ^ i64::from(end.cast_unsigned())
    }
}
