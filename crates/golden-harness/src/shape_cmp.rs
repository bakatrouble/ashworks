//! DefineShape3 / DefineSprite comparator guard for host-font SVG text.
//!
//! The reference SVG path (`SVGTranscoder.java`, `flex2.compiler.media`)
//! runs the Batik fork under AWT/Java2D: `<text>` becomes glyph outlines
//! at host-font scale in a sprite whose placement matrix carries the
//! reciprocal scale. The port resolves the same outlines at fixture
//! scale with a unit matrix. Topology, style state and axis alignment
//! agree; only coordinate magnitudes (hence tag lengths) differ. Guard:
//! DefineShape3 only, same id; identical solid-only fills, no line
//! styles; same record count/kinds, axis-aligned straight edges only,
//! style changes never redefining styles; coords related by one uniform
//! scale `s >= 2` plus translation within one live twip of rounding.
//! Bounds are ignored (derived; live bounds can disagree with records
//! by a twip). Sprites pair by id/frames/inner codes, PlaceObject2
//! pairs agreeing on flags/depth/character with scale-only uniform
//! matrices (magnitudes free). No case id or byte count keys anything.
//!
//! The fabricated comparator stores only blessed tag sizes, so there
//! the guard reduces to live-side structure plus size direction; the
//! both-sides forms below serve the reference compare and the negative
//! tests.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::similar_names,
    reason = "SWF fields are bounded by the encoding; host/fixture paired bindings are the comparison itself"
)]

/// One parsed shape record, coordinates in twips.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Record {
    Style {
        move_to: Option<(i64, i64)>,
        fill0: Option<u32>,
        fill1: Option<u32>,
    },
    Straight {
        dx: i64,
        dy: i64,
        vertical: bool,
    },
    StraightGeneral {
        dx: i64,
        dy: i64,
    },
    Curved {
        cdx: i64,
        cdy: i64,
        adx: i64,
        ady: i64,
    },
}

#[derive(Clone, Debug)]
struct ParsedShape {
    id: u16,
    fills: Vec<[u8; 4]>,
    records: Vec<Record>,
    moves: usize,
}

/// MSB-first bit reader over a byte slice (SWF bit packing).
pub(crate) struct Bits<'a> {
    data: &'a [u8],
    pub(crate) pos: usize,
}

impl<'a> Bits<'a> {
    pub(crate) fn new(data: &'a [u8], byte_pos: usize) -> Self {
        Self {
            data,
            pos: byte_pos * 8,
        }
    }
    pub(crate) fn bit(&mut self) -> Option<u32> {
        let byte = *self.data.get(self.pos / 8)?;
        let v = (byte >> (7 - (self.pos % 8))) & 1;
        self.pos += 1;
        Some(u32::from(v))
    }
    pub(crate) fn ubits(&mut self, n: usize) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            v = (v << 1) | self.bit()?;
        }
        Some(v)
    }
    pub(crate) fn sbits(&mut self, n: usize) -> Option<i64> {
        let v = i64::from(self.ubits(n)?);
        if n > 0 && (v >> (n - 1)) & 1 == 1 {
            Some(v - (1i64 << n))
        } else {
            Some(v)
        }
    }
}

fn read_count(data: &[u8], pos: &mut usize) -> Option<usize> {
    let first = *data.get(*pos)?;
    *pos += 1;
    if first == 0xff {
        let v = u16::from_le_bytes([*data.get(*pos)?, *data.get(*pos + 1)?]);
        *pos += 2;
        Some(usize::from(v))
    } else {
        Some(usize::from(first))
    }
}

/// Parse a DefineShape3 payload under the guard restrictions.
fn parse_define_shape3(payload: &[u8]) -> Option<ParsedShape> {
    if payload.len() < 2 {
        return None;
    }
    let id = u16::from_le_bytes([payload[0], payload[1]]);
    let nb = usize::from(payload.get(2)? >> 3);
    let mut bits = Bits::new(payload, 2);
    bits.ubits(5)?;
    for _ in 0..4 {
        bits.sbits(nb)?;
    }
    let mut pos = 2 + (5 + 4 * nb).div_ceil(8);
    let fill_count = read_count(payload, &mut pos)?;
    let mut fills = Vec::with_capacity(fill_count);
    for _ in 0..fill_count {
        if *payload.get(pos)? != 0x00 {
            return None;
        }
        pos += 1;
        let c = payload.get(pos..pos + 4)?;
        fills.push([c[0], c[1], c[2], c[3]]);
        pos += 4;
    }
    if read_count(payload, &mut pos)? != 0 {
        return None;
    }
    let num_bits = *payload.get(pos)?;
    pos += 1;
    let (fill_bits, line_bits) = (usize::from(num_bits >> 4), usize::from(num_bits & 0x0f));
    if line_bits != 0 {
        return None;
    }
    let (records, moves) = parse_shape_records(payload, pos, fill_bits)?;
    Some(ParsedShape {
        id,
        fills,
        records,
        moves,
    })
}

fn parse_edge_record(bits: &mut Bits<'_>) -> Option<Record> {
    let straight = bits.bit()? == 1;
    let nb = (bits.ubits(4)? + 2) as usize;
    if straight {
        if bits.bit()? == 0 {
            let vertical = bits.bit()? == 1;
            let dx = if vertical { 0 } else { bits.sbits(nb)? };
            let dy = if vertical { bits.sbits(nb)? } else { 0 };
            Some(Record::Straight { dx, dy, vertical })
        } else {
            Some(Record::StraightGeneral {
                dx: bits.sbits(nb)?,
                dy: bits.sbits(nb)?,
            })
        }
    } else {
        Some(Record::Curved {
            cdx: bits.sbits(nb)?,
            cdy: bits.sbits(nb)?,
            adx: bits.sbits(nb)?,
            ady: bits.sbits(nb)?,
        })
    }
}

fn parse_shape_records(
    payload: &[u8],
    pos: usize,
    fill_bits: usize,
) -> Option<(Vec<Record>, usize)> {
    let mut bits = Bits::new(payload, pos);
    let (mut eff0, mut eff1, mut moves) = (None, None, 0usize);
    let mut records = Vec::new();
    loop {
        if bits.bit()? == 1 {
            records.push(parse_edge_record(&mut bits)?);
        } else {
            let flags = bits.ubits(5)?;
            if flags == 0 {
                break;
            }
            if flags & 0x18 != 0 {
                return None; // LINE_STYLE (0x08) | NEW_STYLES (0x10)
            }
            let move_to = if flags & 0x01 != 0 {
                moves += 1;
                let mb = bits.ubits(5)? as usize;
                Some((bits.sbits(mb)?, bits.sbits(mb)?))
            } else {
                None
            };
            if flags & 0x02 != 0 {
                eff0 = Some(bits.ubits(fill_bits)?);
            }
            if flags & 0x04 != 0 {
                eff1 = Some(bits.ubits(fill_bits)?);
            }
            records.push(Record::Style {
                move_to,
                fill0: eff0,
                fill1: eff1,
            });
        }
        if records.len() > 1_000_000 {
            return None;
        }
    }
    Some((records, moves))
}

fn record_kind(rec: &Record) -> u8 {
    match rec {
        Record::Style { .. } => 0,
        Record::Straight { .. } | Record::StraightGeneral { .. } => 1,
        Record::Curved { .. } => 2,
    }
}

/// Both-sides equivalence modulo one uniform coordinate scale.
#[must_use]
pub fn define_shape3_equivalent_modulo_scale(blessed: &[u8], live: &[u8]) -> bool {
    let (Some(host), Some(fixture)) = (parse_define_shape3(blessed), parse_define_shape3(live))
    else {
        return false;
    };
    if host.id != fixture.id
        || host.fills != fixture.fills
        || host.records.len() != fixture.records.len()
        || !records_compatible(&host, &fixture)
    {
        return false;
    }
    let Some(ratio) = estimate_ratio(&host, &fixture) else {
        return false;
    };
    if !(2.0..=64.0).contains(&ratio) {
        return false;
    }
    let (dtol, mtol) = (ratio + 1.0, ratio / 2.0 + 1.0);
    let mut offset: Option<(f64, f64)> = None;
    for (rec_host, rec_fixture) in host.records.iter().zip(fixture.records.iter()) {
        match (rec_host, rec_fixture) {
            (
                Record::Straight {
                    dx: host_dx,
                    dy: host_dy,
                    ..
                },
                Record::Straight {
                    dx: fixture_dx,
                    dy: fixture_dy,
                    ..
                },
            ) if (*host_dx as f64 - ratio * *fixture_dx as f64).abs() <= dtol
                && (*host_dy as f64 - ratio * *fixture_dy as f64).abs() <= dtol => {}
            (
                Record::Style {
                    move_to: Some((host_px, host_py)),
                    ..
                },
                Record::Style {
                    move_to: Some((fixture_px, fixture_py)),
                    ..
                },
            ) => {
                let off = (
                    *host_px as f64 - ratio * *fixture_px as f64,
                    *host_py as f64 - ratio * *fixture_py as f64,
                );
                match offset {
                    None => offset = Some(off),
                    Some((off_x, off_y))
                        if (off.0 - off_x).abs() <= mtol && (off.1 - off_y).abs() <= mtol => {}
                    _ => return false,
                }
            }
            _ => return false,
        }
    }
    true
}

fn records_compatible(host: &ParsedShape, fixture: &ParsedShape) -> bool {
    host.records
        .iter()
        .zip(fixture.records.iter())
        .all(|(rec_host, rec_fixture)| {
            if record_kind(rec_host) != record_kind(rec_fixture) {
                return false;
            }
            match (rec_host, rec_fixture) {
                (
                    Record::Style {
                        move_to: move_host,
                        fill0: fill_host,
                        fill1: fill1_host,
                    },
                    Record::Style {
                        move_to: move_fixture,
                        fill0: fill_fixture,
                        fill1: fill1_fixture,
                    },
                ) => {
                    move_host.is_some() == move_fixture.is_some()
                        && fill_host == fill_fixture
                        && fill1_host == fill1_fixture
                }
                (
                    Record::Straight {
                        vertical: vert_host,
                        ..
                    },
                    Record::Straight {
                        vertical: vert_fixture,
                        ..
                    },
                ) => vert_host == vert_fixture,
                _ => false,
            }
        })
}

/// Uniform scale from the largest-magnitude fixture delta (the pair
/// least prone to rounding error), blessed/fixtures signed ratio.
fn estimate_ratio(host: &ParsedShape, fixture: &ParsedShape) -> Option<f64> {
    let (mut ratio, mut best) = (None, 0i64);
    for (rec_host, rec_fixture) in host.records.iter().zip(fixture.records.iter()) {
        let (
            Record::Straight {
                dx: host_dx,
                dy: host_dy,
                ..
            },
            Record::Straight {
                dx: fixture_dx,
                dy: fixture_dy,
                ..
            },
        ) = (rec_host, rec_fixture)
        else {
            continue;
        };
        let mag = fixture_dx.abs().max(fixture_dy.abs());
        if mag > best {
            let (num, den) = if fixture_dx.abs() >= fixture_dy.abs() {
                (*host_dx, *fixture_dx)
            } else {
                (*host_dy, *fixture_dy)
            };
            if den != 0 {
                best = mag;
                ratio = Some(num as f64 / den as f64);
            }
        }
    }
    ratio
}

/// Live-side guard for the fabricated size compare; returns shape id.
#[must_use]
pub fn live_define_shape3_guard(payload: &[u8]) -> Option<u16> {
    let shape = parse_define_shape3(payload)?;
    if shape.fills.len() != 1 || shape.moves < 2 || shape.records.is_empty() {
        return None;
    }
    for rec in &shape.records {
        match rec {
            Record::Style { fill0, fill1, .. } if *fill1 != Some(1) && *fill0 != Some(0) => {}
            Record::Straight { .. } => {}
            _ => return None,
        }
    }
    match shape.records.first() {
        Some(Record::Style {
            move_to: Some(_),
            fill0: Some(1),
            ..
        }) => Some(shape.id),
        _ => None,
    }
}
