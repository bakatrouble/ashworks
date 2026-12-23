// SPDX-License-Identifier: LGPL-3.0-or-later
//! `EdgeType.write` (Java EdgeType.java:338):
//! packed edge encoding selected by operand
//! ranges, ported branch-for-branch. Missing
//! operand slots (short constructor data) read
//! as 0.

use super::edge_type::{EDGE_H_LINE, EDGE_LINE, EDGE_QUAD, EDGE_V_LINE, EdgeType};
use super::gfx_output_stream::{
    GfxOutputStream, MAX_SINT5, MAX_SINT6, MAX_SINT7, MAX_SINT9, MAX_SINT10, MAX_SINT11,
    MAX_SINT12, MAX_SINT13, MAX_SINT14, MAX_SINT15, MAX_SINT17, MIN_SINT5, MIN_SINT6, MIN_SINT7,
    MIN_SINT9, MIN_SINT10, MIN_SINT11, MIN_SINT12, MIN_SINT13, MIN_SINT14, MIN_SINT15, MIN_SINT17,
};

const EDGE_H12: i32 = 0;
const EDGE_H20: i32 = 1;
const EDGE_V12: i32 = 2;
const EDGE_V20: i32 = 3;
const EDGE_L6: i32 = 4;
const EDGE_L10: i32 = 5;
const EDGE_L14: i32 = 6;
const EDGE_L18: i32 = 7;
const EDGE_C5: i32 = 8;
const EDGE_C7: i32 = 9;
const EDGE_C9: i32 = 10;
const EDGE_C11: i32 = 11;
const EDGE_C13: i32 = 12;
const EDGE_C15: i32 = 13;
const EDGE_C17: i32 = 14;
const EDGE_C19: i32 = 15;
const M1: i32 = 1;
const M2: i32 = 3;
const M3: i32 = 7;
const M5: i32 = 0x1f;
const M6: i32 = 0x3f;
const M7: i32 = 0x7f;

impl EdgeType {
    fn operand(&self, index: usize) -> i32 {
        self.data.get(index).copied().unwrap_or(0)
    }

    /// Writes the packed edge (Java `write`,
    /// EdgeType.java:338).
    pub fn write(&self, sos: &mut GfxOutputStream<'_>) {
        match self.operand(0) {
            EDGE_H_LINE => self.write_h_line(sos),
            EDGE_V_LINE => self.write_v_line(sos),
            EDGE_LINE => self.write_line(sos),
            EDGE_QUAD => self.write_quad(sos),
            _ => {}
        }
    }

    /// Horizontal line edge.
    fn write_h_line(&self, sos: &mut GfxOutputStream<'_>) {
        let x = self.operand(1);
        if (MIN_SINT12..=MAX_SINT12).contains(&x) {
            sos.write_ui8((x << 4) | EDGE_H12);
            sos.write_ui8(x >> 4);
            return;
        }
        sos.write_ui8((x << 4) | EDGE_H20);
        sos.write_ui8(x >> 4);
        sos.write_ui8(x >> 12);
    }

    /// Vertical line edge.
    fn write_v_line(&self, sos: &mut GfxOutputStream<'_>) {
        let y = self.operand(1);
        if (MIN_SINT12..=MAX_SINT12).contains(&y) {
            sos.write_ui8((y << 4) | EDGE_V12);
            sos.write_ui8(y >> 4);
            return;
        }
        sos.write_ui8((y << 4) | EDGE_V20);
        sos.write_ui8(y >> 4);
        sos.write_ui8(y >> 12);
    }

    /// Straight line edge.
    fn write_line(&self, sos: &mut GfxOutputStream<'_>) {
        let x = self.operand(1);
        let y = self.operand(2);
        if (MIN_SINT6..=MAX_SINT6).contains(&x) && (MIN_SINT6..=MAX_SINT6).contains(&y) {
            sos.write_ui8((x << 4) | EDGE_L6);
            sos.write_ui8(((x >> 4) & M2) | (y << 2));
            return;
        }
        if (MIN_SINT10..=MAX_SINT10).contains(&x) && (MIN_SINT10..=MAX_SINT10).contains(&y) {
            sos.write_ui8((x << 4) | EDGE_L10);
            sos.write_ui8(((x >> 4) & M6) | (y << 6));
            sos.write_ui8(y >> 2);
            return;
        }
        if (MIN_SINT14..=MAX_SINT14).contains(&x) && (MIN_SINT14..=MAX_SINT14).contains(&y) {
            sos.write_ui8((x << 4) | EDGE_L14);
            sos.write_ui8(x >> 4);
            sos.write_ui8(((x >> 12) & M2) | (y << 2));
            sos.write_ui8(y >> 6);
            return;
        }
        sos.write_ui8((x << 4) | EDGE_L18);
        sos.write_ui8(x >> 4);
        sos.write_ui8(((x >> 12) & M6) | (y << 6));
        sos.write_ui8(y >> 2);
        sos.write_ui8(y >> 10);
    }

    /// Quadratic edge.
    fn write_quad(&self, sos: &mut GfxOutputStream<'_>) {
        let cx = self.operand(1);
        let cy = self.operand(2);
        let ax = self.operand(3);
        let ay = self.operand(4);
        let mut min_v = cx;
        let mut max_v = cx;
        for value in [cy, ax, ay] {
            if value < min_v {
                min_v = value;
            }
            if value > max_v {
                max_v = value;
            }
        }
        if min_v >= MIN_SINT5 && max_v <= MAX_SINT5 {
            sos.write_ui8((cx << 4) | EDGE_C5);
            sos.write_ui8(((cx >> 4) & M1) | ((cy << 1) & M6) | (ax << 6));
            sos.write_ui8(((ax >> 2) & M3) | (ay << 3));
            return;
        }
        if min_v >= MIN_SINT7 && max_v <= MAX_SINT7 {
            sos.write_ui8((cx << 4) | EDGE_C7);
            sos.write_ui8(((cx >> 4) & M3) | (cy << 3));
            sos.write_ui8(((cy >> 5) & M2) | (ax << 2));
            sos.write_ui8(((ax >> 6) & M1) | (ay << 1));
            return;
        }
        if min_v >= MIN_SINT9 && max_v <= MAX_SINT9 {
            sos.write_ui8((cx << 4) | EDGE_C9);
            sos.write_ui8(((cx >> 4) & M5) | (cy << 5));
            sos.write_ui8(((cy >> 3) & M6) | (ax << 6));
            sos.write_ui8(((ax >> 2) & M7) | (ay << 7));
            sos.write_ui8(ay >> 1);
            return;
        }
        if min_v >= MIN_SINT11 && max_v <= MAX_SINT11 {
            sos.write_ui8((cx << 4) | EDGE_C11);
            sos.write_ui8(((cx >> 4) & M7) | (cy << 7));
            sos.write_ui8(cy >> 1);
            sos.write_ui8(((cy >> 9) & M2) | (ax << 2));
            sos.write_ui8(((ax >> 6) & M5) | (ay << 5));
            sos.write_ui8(ay >> 3);
            return;
        }
        if min_v >= MIN_SINT13 && max_v <= MAX_SINT13 {
            sos.write_ui8((cx << 4) | EDGE_C13);
            sos.write_ui8(cx >> 4);
            sos.write_ui8(((cx >> 12) & M1) | (cy << 1));
            sos.write_ui8(((cy >> 7) & M6) | (ax << 6));
            sos.write_ui8(ax >> 2);
            sos.write_ui8(((ax >> 10) & M3) | (ay << 3));
            sos.write_ui8(ay >> 5);
            return;
        }
        if min_v >= MIN_SINT15 && max_v <= MAX_SINT15 {
            sos.write_ui8((cx << 4) | EDGE_C15);
            sos.write_ui8(cx >> 4);
            sos.write_ui8(((cx >> 12) & M3) | (cy << 3));
            sos.write_ui8(cy >> 5);
            sos.write_ui8(((cy >> 13) & M2) | (ax << 2));
            sos.write_ui8(ax >> 6);
            sos.write_ui8(((ax >> 14) & M1) | (ay << 1));
            sos.write_ui8(ay >> 7);
            return;
        }
        if min_v >= MIN_SINT17 && max_v <= MAX_SINT17 {
            sos.write_ui8((cx << 4) | EDGE_C17);
            sos.write_ui8(cx >> 4);
            sos.write_ui8(((cx >> 12) & M5) | (cy << 5));
            sos.write_ui8(cy >> 3);
            sos.write_ui8(((cy >> 11) & M6) | (ax << 6));
            sos.write_ui8(ax >> 2);
            sos.write_ui8(((ax >> 10) & M7) | (ay << 7));
            sos.write_ui8(ay >> 1);
            sos.write_ui8(ay >> 9);
            return;
        }
        sos.write_ui8((cx << 4) | EDGE_C19);
        sos.write_ui8(cx >> 4);
        sos.write_ui8(((cx >> 12) & M7) | (cy << 7));
        sos.write_ui8(cy >> 1);
        sos.write_ui8(cy >> 9);
        sos.write_ui8(((cy >> 17) & M2) | (ax << 2));
        sos.write_ui8(ax >> 6);
        sos.write_ui8(((ax >> 14) & M5) | (ay << 5));
        sos.write_ui8(ay >> 3);
        sos.write_ui8(ay >> 11);
    }
}
