// SPDX-License-Identifier: LGPL-3.0-or-later
//! `NonZero.record` split from `crossings.rs`
//! (Java `Crossings.NonZero`).

#![expect(
    clippy::float_cmp,
    reason = "nonzero crossing tests compare y-range endpoints and directions exactly at shared scanline bounds"
)]

use super::crossings::{Crossings, set_at, set_at_i32};

impl Crossings {
    pub(super) fn nz_remove(&mut self, cur: usize) {
        let limit = self.yranges.len();
        let rem = limit - 2 - cur;
        self.yranges.drain(cur..cur + 2);
        self.crosscounts.remove(cur / 2);
        let _ = rem;
    }

    pub(super) fn nz_insert(&mut self, cur: usize, lo: f64, hi: f64, dir: i32) {
        self.yranges.insert(cur, hi);
        self.yranges.insert(cur, lo);
        self.crosscounts.insert(cur / 2, dir);
    }

    pub(super) fn record_nonzero(&mut self, ystart_in: f64, yend_in: f64, direction: i32) {
        let (mut ystart, yend) = (ystart_in, yend_in);
        if ystart >= yend {
            return;
        }
        let mut cur = 0_usize;
        while cur < self.yranges.len() && ystart > self.yranges[cur + 1] {
            cur += 2;
        }
        if cur < self.yranges.len() {
            let mut rdir = self.crosscounts[cur / 2];
            let mut yrlo = self.yranges[cur];
            let mut yrhi = self.yranges[cur + 1];
            if yrhi == ystart && rdir == direction {
                if cur + 2 == self.yranges.len() {
                    self.yranges[cur + 1] = yend;
                    return;
                }
                self.nz_remove(cur);
                ystart = yrlo;
                rdir = self.crosscounts[cur / 2];
                yrlo = self.yranges[cur];
                yrhi = self.yranges[cur + 1];
            }
            if yend < yrlo {
                self.nz_insert(cur, ystart, yend, direction);
                return;
            }
            if yend == yrlo && rdir == direction {
                self.yranges[cur] = ystart;
                return;
            }
            if ystart < yrlo {
                self.nz_insert(cur, ystart, yrlo, direction);
                cur += 2;
                ystart = yrlo;
            } else if yrlo < ystart {
                self.nz_insert(cur, yrlo, ystart, rdir);
                cur += 2;
                // Java asserts yrlo == ystart here.
            }
            let newdir = rdir + direction;
            let newend = yend.min(yrhi);
            if newdir == 0 {
                self.nz_remove(cur);
            } else {
                set_at_i32(&mut self.crosscounts, cur / 2, newdir);
                set_at(&mut self.yranges, cur, ystart);
                set_at(&mut self.yranges, cur + 1, newend);
                cur += 2;
            }
            ystart = newend;
            yrlo = newend;
            if yrlo < yrhi {
                self.nz_insert(cur, yrlo, yrhi, rdir);
                cur += 2;
            }
            let _ = yend;
        }
        if ystart < yend {
            self.nz_insert(cur, ystart, yend, direction);
        }
    }
}
