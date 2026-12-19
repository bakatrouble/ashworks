//! `SwfMaker.EncodeABC` port: `-swf classname,width,height[,fps]`
//! options parsing and uncompressed `FWS` movie writing.
//!
//! Two deliberate interop divergences from the Java writer (see
//! `docs/workflow/small-tools.md`): the `DoABC` tag carries a
//! proper flags/name prefix instead of raw ABC bytes, and the
//! debug tags use neutral values (reserved word `0`, zeroed
//! DebugID) instead of Java's hard-coded `0x1975`/UUID bytes —
//! neither carries behavioral meaning.

use crate::asc::flags::java_parse_int;

/// Parsed `-swf` options.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent SwfMaker option flags"
)]
pub struct SwfParams {
    pub class_name: Option<String>,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
    pub debug: bool,
    pub use_network: bool,
    pub broker_local_connection: bool,
    pub broker_product_manager: bool,
}

/// Option-parse failures mirroring `EncodeABC`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwfError {
    /// Token count is not 2, 3 or 4 (`return false`).
    InvalidOptions,
    /// `Integer.parseInt` threw (`NumberFormatException`, uncaught
    /// in Java): carries the offending token and the `SwfMaker`
    /// source line of the failing parse.
    NumberFormat { input: String, line: i32 },
}

fn strip_once(options: &str, marker: &str) -> (String, bool) {
    match options.find(marker) {
        Some(at) => (
            format!("{}{}", &options[..at], &options[at + marker.len()..]),
            true,
        ),
        None => (options.to_string(), false),
    }
}

/// `Integer.parseInt` with the `SwfMaker` line of the call site.
fn parse_field(token: &str, line: i32) -> Result<i32, SwfError> {
    java_parse_int(token).ok_or_else(|| SwfError::NumberFormat {
        input: token.to_string(),
        line,
    })
}

/// Parse `-swf` options exactly like `EncodeABC` (marker stripping
/// in Java order, `StringTokenizer` comma tokens).
pub fn parse_swf_options(options: &str) -> Result<SwfParams, SwfError> {
    let (options, debug) = strip_once(options, ",-g");
    let (options, use_network) = strip_once(&options, ",-usenetwork");
    let (options, broker_local) = strip_once(&options, ",-brokerLocalConnection");
    let (options, broker_pm) = strip_once(&options, ",-brokerProductManager");
    let tokens: Vec<&str> = options.split(',').filter(|t| !t.is_empty()).collect();
    let mut params = SwfParams {
        class_name: None,
        width: 0,
        height: 0,
        fps: 12,
        debug,
        use_network,
        broker_local_connection: broker_local,
        broker_product_manager: broker_pm,
    };
    match tokens.len() {
        2 => {
            params.width = parse_field(tokens[0], 265)?;
            params.height = parse_field(tokens[1], 266)?;
        }
        3 => {
            params.class_name = Some(tokens[0].to_string());
            params.width = parse_field(tokens[1], 270)?;
            params.height = parse_field(tokens[2], 271)?;
        }
        4 => {
            params.class_name = Some(tokens[0].to_string());
            params.width = parse_field(tokens[1], 275)?;
            params.height = parse_field(tokens[2], 276)?;
            params.fps = parse_field(tokens[3], 277)?;
        }
        _ => return Err(SwfError::InvalidOptions),
    }
    Ok(params)
}

/// MSB-first bit writer (`SwfMaker.PutBits`).
struct BitWriter {
    bytes: Vec<u8>,
    bit_buf: u32,
    bit_pos: i32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bit_buf: 0,
            bit_pos: 8,
        }
    }

    fn put_bits(&mut self, mut v: u32, mut n: i32) {
        if n <= 0 {
            return;
        }
        loop {
            v &= 0xFFFF_FFFFu32 >> (32 - n);
            let s = n - self.bit_pos;
            if s <= 0 {
                self.bit_buf |= v << (-s);
                self.bit_pos -= n;
                return;
            }
            self.bit_buf |= v >> s;
            n -= self.bit_pos;
            self.bytes.push(self.bit_buf.to_le_bytes()[0]);
            self.bit_buf = 0;
            self.bit_pos = 8;
        }
    }

    fn flush(&mut self) {
        if self.bit_pos < 8 {
            self.bytes.push(self.bit_buf.to_le_bytes()[0]);
        }
    }
}

fn count_bits(mut v: u32) -> i32 {
    let mut n = 0;
    while v & !0xFu32 != 0 {
        v >>= 4;
        n += 4;
    }
    while v != 0 {
        v >>= 1;
        n += 1;
    }
    n
}

fn check_mag(v: i32, mag: i32) -> i32 {
    let a = if v < 0 { -v } else { v };
    a.max(mag)
}

fn put_rect(out: &mut Vec<u8>, xmin: i32, xmax: i32, ymin: i32, ymax: i32) {
    let mag = check_mag(
        xmin,
        check_mag(xmax, check_mag(ymin, if ymax < 0 { -ymax } else { ymax })),
    );
    let mut nbits = count_bits(mag.cast_unsigned()) + 1;
    if nbits < 15 {
        nbits = 15;
    }
    let mut w = BitWriter::new();
    w.put_bits(nbits.cast_unsigned(), 5);
    for value in [xmin, xmax, ymin, ymax] {
        w.put_bits(value.cast_unsigned(), nbits);
    }
    w.flush();
    out.extend_from_slice(&w.bytes);
}

fn put_word(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes()[..2]);
}

fn put_dword(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn start_tag(out: &mut Vec<u8>, code: i32, big: bool) -> usize {
    let tag_pos = out.len();
    put_word(out, 0);
    if big {
        put_dword(out, 0);
    }
    let _ = code;
    tag_pos
}

fn finish_tag(out: &mut [u8], tag_pos: usize, code: i32, big: bool) {
    let tag_len = i32::try_from(out.len() - tag_pos - if big { 6 } else { 2 }).unwrap_or(i32::MAX);
    let header = if big {
        (code << 6) | 0x3F
    } else {
        (code << 6) | tag_len
    };
    out[tag_pos..tag_pos + 2].copy_from_slice(&header.to_le_bytes()[..2]);
    if big {
        out[tag_pos + 2..tag_pos + 6].copy_from_slice(&tag_len.to_le_bytes());
    }
}

/// Write the uncompressed movie (`EncodeABC` tag plan).
#[must_use]
pub fn encode_swf(abc: &[u8], params: &SwfParams, avm2: bool) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"FWS");
    out.push(if avm2 { 10 } else { 9 });
    put_dword(&mut out, 0);
    put_rect(
        &mut out,
        0,
        params.width.wrapping_mul(20),
        0,
        params.height.wrapping_mul(20),
    );
    put_word(&mut out, params.fps << 8);
    put_word(&mut out, 1);

    let mut flags: i32 = 0x08; // AS3
    if params.use_network {
        flags |= 0x01;
    }
    if params.broker_local_connection {
        flags |= 0x4000;
    }
    if params.broker_product_manager {
        flags |= 0x8000;
    }
    let pos = start_tag(&mut out, 69, false);
    put_dword(&mut out, flags);
    finish_tag(&mut out, pos, 69, false);

    if params.debug {
        let pos = start_tag(&mut out, 64, false);
        put_word(&mut out, 0);
        out.push(0);
        finish_tag(&mut out, pos, 64, false);
        let pos = start_tag(&mut out, 63, false);
        out.extend_from_slice(&[0u8; 16]);
        finish_tag(&mut out, pos, 63, false);
    }

    let pos = start_tag(&mut out, 72, true);
    put_dword(&mut out, 1); // lazy-initialize flag
    out.push(0); // empty script name
    out.extend_from_slice(abc);
    finish_tag(&mut out, pos, 72, true);

    if let Some(class_name) = &params.class_name {
        let pos = start_tag(&mut out, 76, false);
        put_word(&mut out, 1);
        put_word(&mut out, 0);
        out.extend_from_slice(class_name.as_bytes());
        out.push(0);
        finish_tag(&mut out, pos, 76, false);
    }

    let pos = start_tag(&mut out, 1, false);
    finish_tag(&mut out, pos, 1, false);

    let size = i32::try_from(out.len()).unwrap_or(i32::MAX);
    out[4..8].copy_from_slice(&size.to_le_bytes());
    out
}
