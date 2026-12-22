// SPDX-License-Identifier: LGPL-3.0-or-later
//! `EvenOdd.record` split from `crossings.rs`
//! (Java `Crossings.EvenOdd`).

#![expect(
    clippy::float_cmp,
    reason = "even-odd crossing tests compare computed y-range endpoints for exact equality of shared scanline bounds"
)]

use super::crossings::{Crossings, set_at};

impl Crossings {
    pub(super) fn record_even_odd(&mut self, ystart_in: f64, yend_in: f64) {
        let (mut ystart, mut yend) = (ystart_in, yend_in);
        if ystart >= yend {
            return;
        }
        let limit = self.yranges.len();
        let mut from = 0_usize;
        while from < limit && ystart > self.yranges[from + 1] {
            from += 2;
        }
        let mut to = from;
        while from < limit {
            let yrlo = self.yranges[from];
            let yrhi = self.yranges[from + 1];
            from += 2;
            if yend < yrlo {
                set_at(&mut self.yranges, to, ystart);
                set_at(&mut self.yranges, to + 1, yend);
                to += 2;
                ystart = yrlo;
                yend = yrhi;
                continue;
            }
            let (yll, ylh) = if ystart < yrlo {
                (ystart, yrlo)
            } else {
                (yrlo, ystart)
            };
            let (yhl, yhh) = if yend < yrhi {
                (yend, yrhi)
            } else {
                (yrhi, yend)
            };
            if ylh == yhl {
                ystart = yll;
                yend = yhh;
            } else {
                let (mut lo, mut hi) = (ylh, yhl);
                if lo > hi {
                    std::mem::swap(&mut lo, &mut hi);
                }
                if yll != lo {
                    set_at(&mut self.yranges, to, yll);
                    set_at(&mut self.yranges, to + 1, lo);
                    to += 2;
                }
                ystart = hi;
                yend = yhh;
            }
            if ystart >= yend {
                break;
            }
        }
        if to < from && from < limit {
            for i in 0..(limit - from) {
                let v = self.yranges[from + i];
                set_at(&mut self.yranges, to + i, v);
            }
        }
        to += limit - from;
        if ystart < yend {
            set_at(&mut self.yranges, to, ystart);
            set_at(&mut self.yranges, to + 1, yend);
            to += 2;
        }
        self.yranges.truncate(to);
    }
}
