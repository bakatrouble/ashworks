// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (parse + `toSHAPERECORD`) of
//! `com.jpexs.decompiler.flash.types.gfx.EdgeType`
//! (`write` deferred with GFx serialization).
//!
//! The bit unpacking mirrors the Java
//! expressions exactly, including `SInt8`
//! truncation and the signed-byte shift in
//! `Edge_C11`/`Edge_C19`.

use core::fmt;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;

use super::gfx_input_stream::GFxInputStream;

/// Horizontal line edge kind (Java `Edge_HLine`).
pub const EDGE_H_LINE: i32 = 0;
/// Vertical line edge kind (Java `Edge_VLine`).
pub const EDGE_V_LINE: i32 = 1;
/// General line edge kind (Java `Edge_Line`).
pub const EDGE_LINE: i32 = 2;
/// Quadratic edge kind (Java `Edge_Quad`).
pub const EDGE_QUAD: i32 = 3;

/// Java `SInt8`: `(byte) val` sign-extended.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "(byte) cast truncates to the low byte, sign-extended"
)]
fn s_int8(val: i32) -> i32 {
    i32::from((val as u8).cast_signed())
}

/// Sign-extended byte value (Java signed
/// `byte` promotion).
fn s8(byte: u8) -> i32 {
    i32::from(byte.cast_signed())
}

/// One GFx glyph edge (Java `EdgeType.data`:
/// kind + packed coordinate values).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeType {
    /// Packed data (Java `data`): kind followed
    /// by 1 (H/V), 2 (Line) or 4 (Quad) values;
    /// stream-parsed edges always carry 5 slots.
    pub data: Vec<i32>,
}

impl Default for EdgeType {
    fn default() -> Self {
        Self {
            data: vec![EDGE_LINE, 0, 0],
        }
    }
}

impl EdgeType {
    /// Vertical/horizontal line (Java
    /// `(boolean, int)` constructor).
    #[must_use]
    pub fn new_axis(vertical: bool, value: i32) -> Self {
        Self {
            data: vec![if vertical { EDGE_V_LINE } else { EDGE_H_LINE }, value],
        }
    }

    /// General line (Java `(int, int)` constructor).
    #[must_use]
    pub fn new_line(x: i32, y: i32) -> Self {
        Self {
            data: vec![EDGE_LINE, x, y],
        }
    }

    /// Quadratic curve (Java `(int, int, int, int)`
    /// constructor).
    #[must_use]
    pub fn new_quad(cx: i32, cy: i32, ax: i32, ay: i32) -> Self {
        Self {
            data: vec![EDGE_QUAD, cx, cy, ax, ay],
        }
    }

    /// Constructs from stream (Java `(sis)`
    /// constructor via `readEdge`).
    pub fn from_data(sis: &mut GFxInputStream) -> Result<Self, EndOfStreamException> {
        Ok(Self {
            data: read_edge(sis)?,
        })
    }

    /// Converts to a SWF shape record (Java
    /// `toSHAPERECORD`; multiplier is 1 upstream).
    /// Unknown kinds return `None` (Java returns
    /// `null`).
    #[must_use]
    pub fn to_shape_record(&self) -> Option<ShapeRecord> {
        match self.data.first().copied().unwrap_or(-1) {
            EDGE_H_LINE => {
                let mut record = StraightEdgeRecord {
                    general_line_flag: false,
                    delta_x: self.data.get(1).copied().unwrap_or(0),
                    ..StraightEdgeRecord::default()
                };
                record.simplify();
                record.calculate_bits();
                Some(ShapeRecord::Straight(record))
            }
            EDGE_V_LINE => {
                let mut record = StraightEdgeRecord {
                    general_line_flag: false,
                    vert_line_flag: true,
                    delta_y: self.data.get(1).copied().unwrap_or(0),
                    ..StraightEdgeRecord::default()
                };
                record.calculate_bits();
                Some(ShapeRecord::Straight(record))
            }
            EDGE_LINE => {
                let mut record = StraightEdgeRecord {
                    general_line_flag: true,
                    delta_x: self.data.get(1).copied().unwrap_or(0),
                    delta_y: self.data.get(2).copied().unwrap_or(0),
                    ..StraightEdgeRecord::default()
                };
                record.simplify();
                record.calculate_bits();
                Some(ShapeRecord::Straight(record))
            }
            EDGE_QUAD => {
                let mut record = CurvedEdgeRecord {
                    control_delta_x: self.data.get(1).copied().unwrap_or(0),
                    control_delta_y: self.data.get(2).copied().unwrap_or(0),
                    anchor_delta_x: self.data.get(3).copied().unwrap_or(0),
                    anchor_delta_y: self.data.get(4).copied().unwrap_or(0),
                    ..CurvedEdgeRecord::default()
                };
                record.calculate_bits();
                Some(ShapeRecord::Curved(record))
            }
            _ => None,
        }
    }
}

impl fmt::Display for EdgeType {
    /// Java `toString`: `[Edge data:v1, v2, ...]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Edge data:")?;
        for (index, value) in self.data.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{value}")?;
        }
        f.write_str("]")
    }
}

fn read_byte(sis: &mut GFxInputStream) -> Result<u8, EndOfStreamException> {
    u8::try_from(sis.read_ui8()?).map_err(|_| EndOfStreamException::new())
}

/// Bit-unpacking reader (Java `readEdge`).
fn read_edge(sis: &mut GFxInputStream) -> Result<Vec<i32>, EndOfStreamException> {
    let first = read_byte(sis)?;
    let raw1 = read_byte(sis)?;
    let first_i = i32::from(first);
    let raw1_i = i32::from(raw1);
    let mut data = vec![0_i32; 5];
    // (firstByte & 0xff) >> 4 is the shared high nibble.
    let high = first_i >> 4;
    match first & 0x0f {
        0 => {
            // Edge_H12
            data[0] = EDGE_H_LINE;
            data[1] = high | (s_int8(raw1_i) << 4);
        }
        1 => {
            // Edge_H20
            let raw2 = i32::from(read_byte(sis)?);
            data[0] = EDGE_H_LINE;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2) << 12);
        }
        2 => {
            // Edge_V12
            data[0] = EDGE_V_LINE;
            data[1] = high | (s_int8(raw1_i) << 4);
        }
        3 => {
            // Edge_V20
            let raw2 = i32::from(read_byte(sis)?);
            data[0] = EDGE_V_LINE;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2) << 12);
        }
        _ => return read_edge_line(sis, high, raw1, raw1_i, first & 0x0f),
    }
    Ok(data)
}

/// Line edges (low nibble 4-7) of [`read_edge`].
fn read_edge_line(
    sis: &mut GFxInputStream,
    high: i32,
    raw1: u8,
    raw1_i: i32,
    kind: u8,
) -> Result<Vec<i32>, EndOfStreamException> {
    let mut data = vec![0_i32; 5];
    match kind {
        4 => {
            // Edge_L6
            data[0] = EDGE_LINE;
            data[1] = high | (s_int8(raw1_i << 6) >> 2);
            data[2] = s_int8(raw1_i) >> 2;
        }
        5 => {
            // Edge_L10
            let raw2 = i32::from(read_byte(sis)?);
            data[0] = EDGE_LINE;
            data[1] = high | (s_int8(raw1_i << 2) << 2);
            data[2] = (raw1_i >> 6) | (s_int8(raw2) << 2);
        }
        6 => {
            // Edge_L14
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            data[0] = EDGE_LINE;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2 << 6) << 6);
            data[2] = (raw2 >> 2) | (s_int8(raw3) << 6);
        }
        7 => {
            // Edge_L18
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = i32::from(read_byte(sis)?);
            data[0] = EDGE_LINE;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2 << 2) << 10);
            data[2] = (raw2 >> 6) | (raw3 << 2) | (s_int8(raw4) << 10);
        }
        _ => return read_edge_quad(sis, high, raw1, raw1_i, kind),
    }
    Ok(data)
}

/// Quadratic edges (low nibble 8-15) of [`read_edge`].
fn read_edge_quad(
    sis: &mut GFxInputStream,
    high: i32,
    raw1: u8,
    raw1_i: i32,
    kind: u8,
) -> Result<Vec<i32>, EndOfStreamException> {
    let mut data = vec![0_i32; 5];
    match kind {
        8 => {
            // Edge_C5
            let raw2 = i32::from(read_byte(sis)?);
            data[0] = EDGE_QUAD;
            data[1] = high | (s_int8(raw1_i << 7) >> 3);
            data[2] = s_int8(raw1_i << 2) >> 3;
            data[3] = (raw1_i >> 6) | (s_int8(raw2 << 5) >> 3);
            data[4] = s_int8(raw2) >> 3;
        }
        9 => {
            // Edge_C7
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (s_int8(raw1_i << 5) >> 1);
            data[2] = (raw1_i >> 3) | (s_int8(raw2 << 6) >> 1);
            data[3] = (raw2 >> 2) | (s_int8(i32::from(raw3) << 7) >> 1);
            data[4] = s8(raw3) >> 1;
        }
        10 => {
            // Edge_C9
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (s_int8(raw1_i << 3) << 1);
            data[2] = (raw1_i >> 5) | (s_int8(raw2 << 2) << 1);
            data[3] = (raw2 >> 6) | (s_int8(raw3 << 1) << 1);
            data[4] = (raw3 >> 7) | (s_int8(i32::from(raw4)) << 1);
        }
        11 => {
            // Edge_C11
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = i32::from(read_byte(sis)?);
            let raw5 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (s_int8(raw1_i << 1) << 3);
            data[2] = (s8(raw1) >> 7) | (raw2 << 1) | (s_int8(raw3 << 6) << 3);
            data[3] = (raw3 >> 2) | (s_int8(raw4 << 3) << 3);
            data[4] = (raw4 >> 5) | (s_int8(i32::from(raw5)) << 3);
        }
        12 => {
            // Edge_C13
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = i32::from(read_byte(sis)?);
            let raw5 = i32::from(read_byte(sis)?);
            let raw6 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2 << 7) << 5);
            data[2] = (raw2 >> 1) | (s_int8(raw3 << 2) << 5);
            data[3] = (raw3 >> 6) | (raw4 << 2) | (s_int8(raw5 << 5) << 5);
            data[4] = (raw5 >> 3) | (s_int8(i32::from(raw6)) << 5);
        }
        13 => {
            // Edge_C15
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = i32::from(read_byte(sis)?);
            let raw5 = i32::from(read_byte(sis)?);
            let raw6 = i32::from(read_byte(sis)?);
            let raw7 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2 << 5) << 7);
            data[2] = (raw2 >> 3) | (raw3 << 5) | (s_int8(raw4 << 6) << 7);
            data[3] = (raw4 >> 2) | (raw5 << 6) | (s_int8(raw6 << 7) << 7);
            data[4] = (raw6 >> 1) | (s_int8(i32::from(raw7)) << 7);
        }
        14 => {
            // Edge_C17
            let raw2 = i32::from(read_byte(sis)?);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = i32::from(read_byte(sis)?);
            let raw5 = i32::from(read_byte(sis)?);
            let raw6 = i32::from(read_byte(sis)?);
            let raw7 = i32::from(read_byte(sis)?);
            let raw8 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (raw1_i << 4) | (s_int8(raw2 << 3) << 9);
            data[2] = (raw2 >> 5) | (raw3 << 3) | (s_int8(raw4 << 2) << 9);
            data[3] = (raw4 >> 6) | (raw5 << 2) | (s_int8(raw6 << 1) << 9);
            data[4] = (raw6 >> 7) | (raw7 << 1) | (s_int8(i32::from(raw8)) << 9);
        }
        _ => {
            // Edge_C19 (low nibble 15)
            let raw2 = read_byte(sis)?;
            let raw2_i = i32::from(raw2);
            let raw3 = i32::from(read_byte(sis)?);
            let raw4 = i32::from(read_byte(sis)?);
            let raw5 = i32::from(read_byte(sis)?);
            let raw6 = i32::from(read_byte(sis)?);
            let raw7 = i32::from(read_byte(sis)?);
            let raw8 = i32::from(read_byte(sis)?);
            let raw9 = read_byte(sis)?;
            data[0] = EDGE_QUAD;
            data[1] = high | (raw1_i << 4) | (s_int8(s8(raw2) << 1) << 11);
            data[2] = (raw2_i >> 7) | (raw3 << 1) | (raw4 << 9) | (s_int8(raw5 << 6) << 11);
            data[3] = (raw5 >> 2) | (raw6 << 6) | (s_int8(raw7 << 3) << 11);
            data[4] = (raw7 >> 5) | (raw8 << 3) | (s_int8(i32::from(raw9)) << 11);
        }
    }
    Ok(data)
}
