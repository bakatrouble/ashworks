//! Synthetic tests for the DefineShape3/DefineSprite scale guard
//! (`SVG-SHAPE-SCALE`). Payloads are hand-built bit streams; digits are
//! invented small coordinates, the rule keys off structure and one
//! uniform scale only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::similar_names,
    reason = "integration test: fail loudly on bugs"
)]

use golden_harness::shape_cmp::{define_shape3_equivalent_modulo_scale, live_define_shape3_guard};
use golden_harness::sprite_cmp::{define_sprite_equivalent_modulo_scale, live_define_sprite_guard};

/// Smallest signed bit count holding `v` (at least 1).
fn sbits_needed(v: i64) -> u32 {
    let mut n = 1u32;
    while v < -(1i64 << (n - 1)) || v >= (1i64 << (n - 1)) {
        n += 1;
    }
    n
}

#[derive(Default)]
struct BitW {
    bytes: Vec<u8>,
    cur: u32,
    used: u32,
}

impl BitW {
    fn push(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            self.cur = (self.cur << 1) | ((v >> i) & 1);
            self.used += 1;
            if self.used == 8 {
                self.bytes.push(self.cur as u8);
                self.cur = 0;
                self.used = 0;
            }
        }
    }
    fn spush(&mut self, v: i64, n: u32) {
        let masked = (v as u32) & if n >= 32 { u32::MAX } else { (1u32 << n) - 1 };
        self.push(masked, n);
    }
    fn done(mut self) -> Vec<u8> {
        if self.used > 0 {
            self.cur <<= 8 - self.used;
            self.bytes.push(self.cur as u8);
        }
        self.bytes
    }
}

#[derive(Clone, Copy)]
enum Rec {
    Style { mv: Option<(i64, i64)>, fill0: bool },
    Line(i64, i64),
    GenLine(i64, i64),
    Curve(i64, i64, i64, i64),
}

fn shape_payload(id: u16, fills: &[[u8; 4]], lines: u8, recs: &[Rec]) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    // RECT bounds (0,1000,0,1000) at 11 bits.
    let mut rect = BitW::default();
    rect.push(11, 5);
    for v in [0i64, 1000, 0, 1000] {
        rect.spush(v, 11);
    }
    out.extend(rect.done());
    out.push(fills.len() as u8);
    for f in fills {
        out.push(0x00);
        out.extend_from_slice(f);
    }
    out.push(lines);
    if lines > 0 {
        out.extend_from_slice(&[20, 0, 0, 0, 0, 255]); // width + RGBA (unparsed)
    }
    out.push(0x20); // fill_bits=2, line_bits=0
    let mut bits = BitW::default();
    for rec in recs {
        match *rec {
            Rec::Style { mv, fill0 } => {
                bits.push(0, 1);
                bits.push(u32::from(mv.is_some()) | (u32::from(fill0) << 1), 5);
                if let Some((x, y)) = mv {
                    let mb = sbits_needed(x.abs().max(y.abs())).max(1);
                    bits.push(mb, 5);
                    bits.spush(x, mb);
                    bits.spush(y, mb);
                }
                if fill0 {
                    bits.push(1, 2);
                }
            }
            Rec::Line(dx, dy) => {
                let nb = sbits_needed(dx.abs().max(dy.abs())).max(2);
                bits.push(1, 1);
                bits.push(1, 1);
                bits.push(nb - 2, 4);
                if dx == 0 || dy == 0 {
                    bits.push(0, 1);
                    let vertical = dx == 0;
                    bits.push(u32::from(vertical), 1);
                    if vertical {
                        bits.spush(dy, nb);
                    } else {
                        bits.spush(dx, nb);
                    }
                } else {
                    bits.push(1, 1);
                    bits.spush(dx, nb);
                    bits.spush(dy, nb);
                }
            }
            Rec::GenLine(dx, dy) => {
                let nb = sbits_needed(dx.abs().max(dy.abs())).max(2);
                bits.push(1, 1);
                bits.push(1, 1);
                bits.push(nb - 2, 4);
                bits.push(1, 1);
                bits.spush(dx, nb);
                bits.spush(dy, nb);
            }
            Rec::Curve(a, b, c, d) => {
                let nb = sbits_needed(a.abs().max(b.abs()).max(c.abs()).max(d.abs())).max(2);
                bits.push(1, 1);
                bits.push(0, 1);
                bits.push(nb - 2, 4);
                for v in [a, b, c, d] {
                    bits.spush(v, nb);
                }
            }
        }
    }
    bits.push(0, 1);
    bits.push(0, 5);
    out.extend(bits.done());
    out
}

fn small_recs() -> Vec<Rec> {
    vec![
        Rec::Style {
            mv: Some((10, 80)),
            fill0: true,
        },
        Rec::Line(0, -60),
        Rec::Line(11, 0),
        Rec::Line(0, 20),
        Rec::Style {
            mv: Some((90, 10)),
            fill0: false,
        },
        Rec::Line(0, -12),
        Rec::Line(11, 0),
        Rec::Style {
            mv: Some((90, 80)),
            fill0: true,
        },
        Rec::Line(0, -50),
        Rec::Line(-11, 0),
    ]
}

fn scaled_recs(factor: i64) -> Vec<Rec> {
    small_recs()
        .iter()
        .map(|r| match *r {
            Rec::Style { mv, fill0 } => Rec::Style {
                mv: mv.map(|(x, y)| (x * factor, y * factor)),
                fill0,
            },
            Rec::Line(dx, dy) => Rec::Line(dx * factor, dy * factor),
            other => other,
        })
        .collect()
}

fn matrix_bytes(sx: i64, tx: Option<i64>) -> Vec<u8> {
    let mut bits = BitW::default();
    bits.push(1, 1);
    let nb = sbits_needed(sx).max(1);
    bits.push(nb, 5);
    bits.spush(sx, nb);
    bits.spush(sx, nb);
    bits.push(0, 1); // no rotate/skew
    match tx {
        None => bits.push(0, 5),
        Some(v) => {
            let nt = sbits_needed(v).max(1);
            bits.push(nt, 5);
            bits.spush(v, nt);
            bits.spush(0, nt);
        }
    }
    bits.done()
}

fn sprite_payload(id: u16, frames: u16, places: &[(u16, u16, i64, Option<i64>)]) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    out.extend(frames.to_le_bytes());
    for &(depth, character, sx, tx) in places {
        let mut body = vec![0x06u8];
        body.extend(depth.to_le_bytes());
        body.extend(character.to_le_bytes());
        body.extend(matrix_bytes(sx, tx));
        let hdr = (26u16 << 6) | (body.len() as u16);
        out.extend(hdr.to_le_bytes());
        out.extend(body);
    }
    out.extend(0u16.to_le_bytes());
    out
}

const BLACK: [u8; 4] = [0, 0, 0, 255];

#[test]
fn shape_equivalent_at_uniform_scale() {
    let small = shape_payload(1, &[BLACK], 0, &small_recs());
    let big = shape_payload(1, &[BLACK], 0, &scaled_recs(8));
    assert!(define_shape3_equivalent_modulo_scale(&big, &small));
    assert!(!define_shape3_equivalent_modulo_scale(&small, &big));
}

#[test]
fn shape_negatives_still_diverge() {
    let small = shape_payload(1, &[BLACK], 0, &small_recs());
    let big = shape_payload(1, &[BLACK], 0, &scaled_recs(8));
    // Different record count.
    let mut many = scaled_recs(8);
    many.push(Rec::Line(0, 8));
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[BLACK], 0, &many),
        &small
    ));
    // Different record kind at the same position (curve vs straight).
    let mut curved = scaled_recs(8);
    curved[1] = Rec::Curve(0, -480, 0, -480);
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[BLACK], 0, &curved),
        &small
    ));
    // General (non-axis-aligned) straight edge.
    let mut general = scaled_recs(8);
    general[1] = Rec::GenLine(8, -480);
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[BLACK], 0, &general),
        &small
    ));
    // Different fill color.
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[[255, 0, 0, 255]], 0, &scaled_recs(8)),
        &small
    ));
    // Line styles present on one side.
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[BLACK], 1, &scaled_recs(8)),
        &small
    ));
    // Same topology, coords not one uniform scale (one delta way off).
    let mut off = scaled_recs(8);
    off[2] = Rec::Line(200, 0);
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[BLACK], 0, &off),
        &small
    ));
    // Axis direction differs (vertical vs horizontal).
    let mut swapped = scaled_recs(8);
    swapped[1] = Rec::Line(-480, 0);
    assert!(!define_shape3_equivalent_modulo_scale(
        &shape_payload(1, &[BLACK], 0, &swapped),
        &small
    ));
    // Sanity: the unmodified pair is equivalent, so negatives are the edits.
    assert!(define_shape3_equivalent_modulo_scale(&big, &small));
}

#[test]
fn live_shape_guard_negatives() {
    let small = shape_payload(7, &[BLACK], 0, &small_recs());
    assert_eq!(live_define_shape3_guard(&small), Some(7));
    // Curved edge present.
    let mut curved = small_recs();
    curved[1] = Rec::Curve(0, -60, 0, -60);
    assert_eq!(
        live_define_shape3_guard(&shape_payload(7, &[BLACK], 0, &curved)),
        None
    );
    // Two fills.
    assert_eq!(
        live_define_shape3_guard(&shape_payload(7, &[BLACK, BLACK], 0, &small_recs())),
        None
    );
    // Single subpath (only the first move).
    let one_move = vec![
        Rec::Style {
            mv: Some((10, 80)),
            fill0: true,
        },
        Rec::Line(0, -60),
        Rec::Line(11, 0),
    ];
    assert_eq!(
        live_define_shape3_guard(&shape_payload(7, &[BLACK], 0, &one_move)),
        None
    );
    // Stroke present.
    assert_eq!(
        live_define_shape3_guard(&shape_payload(7, &[BLACK], 1, &small_recs())),
        None
    );
}

#[test]
fn sprite_equivalence_and_live_guard() {
    // 0.125 (8192) vs 1.0 (65536) fixed16 uniform scales, same placement.
    let blessed = sprite_payload(2, 0, &[(1, 7, 8192, None)]);
    let live = sprite_payload(2, 0, &[(1, 7, 65536, None)]);
    assert!(define_sprite_equivalent_modulo_scale(&blessed, &live));
    // Character differs.
    let other_char = sprite_payload(2, 0, &[(1, 8, 65536, None)]);
    assert!(!define_sprite_equivalent_modulo_scale(
        &blessed,
        &other_char
    ));
    // Two placements differ in inner structure.
    let two = sprite_payload(2, 0, &[(1, 7, 65536, None), (2, 7, 65536, None)]);
    assert!(!define_sprite_equivalent_modulo_scale(&blessed, &two));
    // Live guard: exact shape placement passes; translate/depth fail.
    assert!(live_define_sprite_guard(&live, 7));
    assert!(!live_define_sprite_guard(&live, 8));
    let translated = sprite_payload(2, 0, &[(1, 7, 65536, Some(5))]);
    assert!(!live_define_sprite_guard(&translated, 7));
    let deep = sprite_payload(2, 0, &[(2, 7, 65536, None)]);
    assert!(!live_define_sprite_guard(&deep, 7));
    assert!(!live_define_sprite_guard(&two, 7));
}
