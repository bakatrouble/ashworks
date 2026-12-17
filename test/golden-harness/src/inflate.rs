//! DEFLATE inflate for CWS SWF bodies (RFC 1951, std only).

use std::collections::HashMap;

/// Decompress a CWS (zlib) SWF body. Returns `None` for non-CWS files.
#[must_use]
pub fn swf_uncompressed(swf: &[u8]) -> Option<Vec<u8>> {
    if swf.len() < 8 || &swf[0..3] != b"CWS" {
        return None;
    }
    // Minimal zlib (stored/fixed/dynamic Huffman) inflate — the SDK emits
    // zlib streams miniz_oxide-style; dependency-free inflate:
    inflate_zlib(&swf[8..])
}

/// Tiny zlib inflate (RFC 1950 wrapper + RFC 1951 blocks). Supports stored,
/// fixed and dynamic Huffman blocks; suffices for SDK-emitted SWFs.
fn inflate_zlib(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 2 || data[0] & 0x0f != 8 {
        return None;
    }
    let mut br = BitReader {
        data,
        byte: 2,
        bit: 0,
    };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let final_block = br.bits(1)? != 0;
        match br.bits(2)? {
            0 => {
                br.align();
                let len = br.bits(16)? as usize;
                let nlen = br.bits(16)? as usize;
                if len ^ 0xffff != nlen {
                    return None;
                }
                for _ in 0..len {
                    out.push(br.byte()?);
                }
            }
            1 => inflate_fixed(&mut br, &mut out)?,
            2 => inflate_dynamic(&mut br, &mut out)?,
            _ => return None,
        }
        if final_block {
            break;
        }
    }
    Some(out)
}

struct BitReader<'a> {
    data: &'a [u8],
    byte: usize,
    bit: u8,
}

impl BitReader<'_> {
    fn bits(&mut self, n: u8) -> Option<u32> {
        let mut v = 0u32;
        for k in 0..n {
            if self.byte >= self.data.len() {
                return None;
            }
            v |= u32::from((self.data[self.byte] >> self.bit) & 1) << k;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.byte += 1;
            }
        }
        Some(v)
    }
    fn align(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.byte += 1;
        }
    }
    fn byte(&mut self) -> Option<u8> {
        self.align();
        if self.byte >= self.data.len() {
            return None;
        }
        let b = self.data[self.byte];
        self.byte += 1;
        Some(b)
    }
}

fn huffman_decode(br: &mut BitReader, max_bits: u8, table: &[HashMap<u16, u16>]) -> Option<u16> {
    let mut code = 0u16;
    for len in 1..=max_bits {
        code |= u16::try_from(br.bits(1)?).ok()? << (len - 1);
        // stored reversed (LSB-first read): table keyed by (len, code)
        if let Some(sym) = table.get(len as usize).and_then(|m| m.get(&code)) {
            return Some(*sym);
        }
    }
    None
}

fn build_table(lengths: &[u8]) -> Vec<HashMap<u16, u16>> {
    // Canonical Huffman, LSB-first codes; table[len][code] = symbol.
    let max = lengths.iter().copied().max().unwrap_or(0);
    let mut table: Vec<HashMap<u16, u16>> = vec![HashMap::new(); usize::from(max) + 1];
    let mut code = 0u32;
    let mut next_code: HashMap<u8, u32> = HashMap::new();
    for len in 1..=max {
        code <<= 1;
        next_code.insert(len, code);
        for (sym, l) in lengths.iter().enumerate() {
            if *l == len {
                // reverse `len` bits for LSB-first compare; out-of-range
                // values are corrupt tables, so skip fail-closed
                let mut rev = 0u32;
                for k in 0..len {
                    rev |= ((code >> k) & 1) << (len - 1 - k);
                }
                if let (Ok(rev), Ok(sym)) = (u16::try_from(rev), u16::try_from(sym)) {
                    table[usize::from(len)].insert(rev, sym);
                }
                code += 1;
            }
        }
    }
    table
}

fn max_len(table: &[HashMap<u16, u16>]) -> u8 {
    u8::try_from(table.len().saturating_sub(1)).unwrap_or(u8::MAX)
}

fn decode_block(
    br: &mut BitReader,
    lit: &[HashMap<u16, u16>],
    dist: &[HashMap<u16, u16>],
    out: &mut Vec<u8>,
) -> Option<()> {
    let lit_max = max_len(lit);
    let dist_max = max_len(dist);
    loop {
        let sym = huffman_decode(br, lit_max, lit)?;
        match sym {
            0..=255 => out.push(u8::try_from(sym).ok()?),
            256 => break,
            257..=285 => {
                let extra_bits = [
                    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5,
                    5, 5, 0,
                ][(sym - 257) as usize];
                let base = [
                    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67,
                    83, 99, 115, 131, 163, 195, 227, 258,
                ][(sym - 257) as usize];
                let len = base + br.bits(extra_bits)? as usize;
                let dsym = huffman_decode(br, dist_max, dist)?;
                let d_extra = [
                    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11,
                    11, 12, 12, 13, 13,
                ][dsym as usize];
                let d_base = [
                    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769,
                    1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
                ][dsym as usize];
                let dist = d_base + br.bits(d_extra)? as usize;
                let start = out.len().checked_sub(dist)?;
                for k in 0..len {
                    let b = out[start + k];
                    out.push(b);
                }
            }
            _ => return None,
        }
    }
    Some(())
}

fn inflate_fixed(br: &mut BitReader, out: &mut Vec<u8>) -> Option<()> {
    let mut lit_len = vec![8u8; 288];
    for v in &mut lit_len[144..256] {
        *v = 9;
    }
    for v in &mut lit_len[256..280] {
        *v = 7;
    }
    for v in &mut lit_len[280..288] {
        *v = 8;
    }
    let lit = build_table(&lit_len);
    let dist = build_table(&[5u8; 32]);
    decode_block(br, &lit, &dist, out)
}

fn inflate_dynamic(br: &mut BitReader, out: &mut Vec<u8>) -> Option<()> {
    let hlit = br.bits(5)? as usize + 257;
    let hdist = br.bits(5)? as usize + 1;
    let hclen = br.bits(4)? as usize + 4;
    let order = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let mut cl_len = vec![0u8; 19];
    for k in 0..hclen {
        cl_len[order[k]] = u8::try_from(br.bits(3)?).ok()?;
    }
    let cl = build_table(&cl_len);
    let cl_max = max_len(&cl);
    let mut lens: Vec<u8> = Vec::with_capacity(hlit + hdist);
    while lens.len() < hlit + hdist {
        let sym = huffman_decode(br, cl_max, &cl)?;
        match sym {
            0..=15 => lens.push(u8::try_from(sym).ok()?),
            16 => {
                let rep = br.bits(2)? as usize + 3;
                let prev = *lens.last()?;
                for _ in 0..rep {
                    lens.push(prev);
                }
            }
            17 => {
                let rep = br.bits(3)? as usize + 3;
                lens.extend(std::iter::repeat_n(0, rep));
            }
            18 => {
                let rep = br.bits(7)? as usize + 11;
                lens.extend(std::iter::repeat_n(0, rep));
            }
            _ => return None,
        }
    }
    let lit = build_table(&lens[..hlit]);
    let dist = build_table(&lens[hlit..]);
    decode_block(br, &lit, &dist, out)
}
