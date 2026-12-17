//! Method/class/script key refinement and the final canonical ABC
//! hash (see [`crate::abc_canon`] for the design). Mirrors the `Canon`
//! half of `abc_canon.py` in `tests/fabricated/gen_shared/`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "AVM2 u30/u32 fields and code offsets are bounded by the encoding"
)]

use crate::abc_canon::{Abc, Enc};
use crate::abc_canon_encode::{Canon, ROUNDS, resolve, sha};
use crate::sha256::sha256_hex;

impl Canon {
    fn method_key(
        &self,
        idx: usize,
        mkeys: Option<&[Vec<u8>]>,
        ckeys: Option<&[Vec<u8>]>,
    ) -> Vec<u8> {
        let mut e = Enc::new();
        e.tag(b'W');
        e.bs(&self.sigs[idx]);
        let bodies = &self.by_method[idx];
        e.w_u64(bodies.len() as u64);
        let mut encs: Vec<Vec<u8>> = bodies
            .iter()
            .map(|&bi| self.body_enc(&self.bodies[bi], mkeys, ckeys))
            .collect();
        encs.sort();
        for enc in &encs {
            e.bs(enc);
        }
        sha(&e.done())
    }

    fn class_pair_key(
        &self,
        i: usize,
        mkeys: Option<&[Vec<u8>]>,
        ckeys: Option<&[Vec<u8>]>,
    ) -> Vec<u8> {
        let abc = &self.abc;
        let mut e = Enc::new();
        e.tag(b'K');
        match abc.instances.get(i) {
            Some(inst) => {
                let mut x = Enc::new();
                x.tag(b'I');
                let nk = abc.key_mn(inst.name, 0);
                x.bs(&nk);
                let sk = abc.key_mn(inst.sup, 0);
                x.bs(&sk);
                x.w_u8(inst.flags);
                x.w_u64(u64::from(inst.prot.is_some()));
                if let Some(prot) = inst.prot {
                    let pk = abc.key_ns(prot);
                    x.bs(&pk);
                }
                x.w_u64(inst.ifaces.len() as u64);
                for &f in &inst.ifaces {
                    let fk = abc.key_mn(f, 0);
                    x.bs(&fk);
                }
                let rk = resolve(mkeys, inst.iinit, b"@m", b'm');
                x.bs(&rk);
                let tl = self.trait_list(&inst.traits, mkeys, ckeys);
                x.b.extend_from_slice(&tl);
                let done = x.done();
                e.bs(&done);
            }
            None => e.bs(b""),
        }
        match abc.classes.get(i) {
            Some(cls) => {
                let mut x = Enc::new();
                x.tag(b'C');
                let rk = resolve(mkeys, cls.cinit, b"@m", b'm');
                x.bs(&rk);
                let tl = self.trait_list(&cls.traits, mkeys, ckeys);
                x.b.extend_from_slice(&tl);
                let done = x.done();
                e.bs(&done);
            }
            None => e.bs(b""),
        }
        sha(&e.done())
    }

    fn script_key(
        &self,
        idx: usize,
        mkeys: Option<&[Vec<u8>]>,
        ckeys: Option<&[Vec<u8>]>,
    ) -> Vec<u8> {
        let script = &self.abc.scripts[idx];
        let mut e = Enc::new();
        e.tag(b'R');
        let rk = resolve(mkeys, script.init, b"@m", b'm');
        e.bs(&rk);
        let tl = self.trait_list(&script.traits, mkeys, ckeys);
        e.b.extend_from_slice(&tl);
        sha(&e.done())
    }

    fn hash(&self, flags: u32, name: &[u8]) -> String {
        let abc = &self.abc;
        let npairs = abc.instances.len().max(abc.classes.len());
        let mut mkeys: Option<Vec<Vec<u8>>> = None;
        let mut ckeys: Option<Vec<Vec<u8>>> = None;
        for _round in 0..ROUNDS {
            let new_m: Vec<Vec<u8>> = (0..abc.methods.len())
                .map(|i| self.method_key(i, mkeys.as_deref(), ckeys.as_deref()))
                .collect();
            let new_c: Vec<Vec<u8>> = (0..npairs)
                .map(|i| self.class_pair_key(i, mkeys.as_deref(), ckeys.as_deref()))
                .collect();
            mkeys = Some(new_m);
            ckeys = Some(new_c);
        }
        let mkeys = mkeys.unwrap_or_default();
        let ckeys = ckeys.unwrap_or_default();
        let mut e = Enc::new();
        e.tag(b'A');
        e.bs(name);
        e.w_u64(u64::from(flags));
        e.w_u64(u64::from(abc.minor));
        e.w_u64(u64::from(abc.major));
        let pools: Vec<Vec<Vec<u8>>> = vec![
            (1..abc.ints.len()).map(|i| abc.key_int(i as u32)).collect(),
            (1..abc.uints.len())
                .map(|i| abc.key_uint(i as u32))
                .collect(),
            (1..abc.doubles.len())
                .map(|i| abc.key_double(i as u32))
                .collect(),
            (1..abc.decimals.len())
                .map(|i| abc.key_decimal(i as u32))
                .collect(),
            (1..abc.strings.len())
                .map(|i| abc.key_string(i as u32))
                .collect(),
            (1..abc.namespaces.len())
                .map(|i| abc.key_ns(i as u32))
                .collect(),
            (1..abc.nssets.len())
                .map(|i| abc.key_nsset(i as u32))
                .collect(),
            (1..abc.multinames.len())
                .map(|i| abc.key_mn(i as u32, 0))
                .collect(),
        ];
        for keys in &pools {
            e.w_u64(keys.len() as u64);
            let mut sorted = keys.clone();
            sorted.sort();
            for k in &sorted {
                e.bs(k);
            }
        }
        e.w_u64(self.md_keys.len() as u64);
        let mut md = self.md_keys.clone();
        md.sort();
        for k in &md {
            e.bs(k);
        }
        e.w_u64(mkeys.len() as u64);
        let mut sorted = mkeys.clone();
        sorted.sort();
        for k in &sorted {
            e.bs(k);
        }
        e.w_u64(ckeys.len() as u64);
        let mut sorted = ckeys.clone();
        sorted.sort();
        for k in &sorted {
            e.bs(k);
        }
        let mut scripts: Vec<Vec<u8>> = (0..abc.scripts.len())
            .map(|i| self.script_key(i, Some(&mkeys), Some(&ckeys)))
            .collect();
        e.w_u64(scripts.len() as u64);
        scripts.sort();
        for k in &scripts {
            e.bs(k);
        }
        let mut orphans: Vec<Vec<u8>> = self
            .bodies
            .iter()
            .filter(|b| (b.method as usize) >= abc.methods.len())
            .map(|b| self.body_enc(b, Some(&mkeys), Some(&ckeys)))
            .collect();
        e.w_u64(orphans.len() as u64);
        orphans.sort();
        for k in &orphans {
            e.bs(k);
        }
        sha256_hex(&e.done())
    }
}

/// Canonical SHA-256 of one ABC image (no DoABC flags/name).
///
/// # Errors
/// Returns `Err` when the bytes are not a parseable ABC (truncated,
/// trailing garbage, unknown opcode or bad pool kind).
pub fn abc_sha256(data: &[u8]) -> Result<String, String> {
    Ok(Canon::new(Abc::parse(data)?)?.hash(0, b""))
}

/// Canonical SHA-256 of one DoABC payload (`flags` u32 LE + name
/// cstring + ABC bytes); flags and name are compared content.
///
/// # Errors
/// Returns `Err` on a short/unterminated payload or any ABC parse error.
pub fn doabc_sha256(payload: &[u8]) -> Result<String, String> {
    if payload.len() < 4 {
        return Err("DoABC payload too short".to_string());
    }
    let flags = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let nul = payload[4..]
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| "DoABC name unterminated".to_string())?
        + 4;
    Ok(Canon::new(Abc::parse(&payload[nul + 1..])?)?.hash(flags, &payload[4..nul]))
}

/// Debug-path shape of one DoABC payload for the fabricated
/// comparator's stale-hash bridge (`ABC-DEBUG-PATH`): when the unit's
/// string pool holds at least one debug-file name — a reconstructed
/// name (`BytecodeEmitter.java:146-174`, directory = segment before
/// the first `;`) or a plain absolutized source path (directory =
/// segment before the last separator, per
/// `parity_mask::plain_debug_path_split`) — and every such name shares
/// one directory prefix, returns `(directory byte length, entry
/// count)`. `None` for unparseable payloads, no such strings, or
/// mixed dirs.
#[must_use]
pub fn doabc_debug_path_shape(payload: &[u8]) -> Option<(usize, usize)> {
    if payload.len() < 4 {
        return None;
    }
    let nul = payload[4..].iter().position(|&b| b == 0)? + 4;
    let abc = Abc::parse(payload.get(nul + 1..)?).ok()?;
    let mut dir: Option<&[u8]> = None;
    let mut entries = 0usize;
    for entry in abc.strings.iter().skip(1) {
        let Ok(text) = std::str::from_utf8(entry) else {
            continue;
        };
        let admissible = crate::parity_mask::debug_path_split(text)
            .map(|(d, _)| d)
            .or_else(|| crate::parity_mask::plain_debug_path_split(text).map(|(d, _)| d));
        let Some(d) = admissible else {
            continue;
        };
        if entry.len() >= 128 {
            // The size-delta arithmetic assumes one-byte u30 lengths.
            return None;
        }
        match dir {
            None => dir = Some(d.as_bytes()),
            Some(prev) if prev == d.as_bytes() => {}
            Some(_) => return None,
        }
        entries += 1;
    }
    let dir = dir?;
    Some((dir.len(), entries))
}

/// Phase-out order shape of one DoABC payload (`PHASEOUT-ORDER`
/// bridge in the fabricated comparator): `Some(triples)` when the
/// unit contains at least one permutable run of >= 2 independent
/// assignment units `[object push][pure value][setproperty]` with distinct property
/// keys (see `Canon::permutable_assignment_triples`), where the
/// count is the total number of triples in such runs; `None` for
/// unparseable payloads or units without any such run.
#[must_use]
pub fn doabc_phaseout_order_shape(payload: &[u8]) -> Option<usize> {
    if payload.len() < 4 {
        return None;
    }
    let nul = payload[4..].iter().position(|&b| b == 0)? + 4;
    let abc = Abc::parse(payload.get(nul + 1..)?).ok()?;
    let canon = Canon::new(abc).ok()?;
    let triples = canon.permutable_assignment_triples();
    (triples > 0).then_some(triples)
}

/// Raw DoABC (tag 82) payloads of a SWF, in tag order (same walk and
/// errors as [`swf_doabc_sha256`], without hashing).
///
/// # Errors
/// Returns `Err` for non-SWF input or a truncated tag stream.
pub fn swf_doabc_payloads(swf: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    doabc_payloads_from_body(&swf_body(swf)?)
}

fn swf_body(swf: &[u8]) -> Result<Vec<u8>, String> {
    if swf.len() < 8 {
        return Err("not a CWS/FWS SWF".to_string());
    }
    let body: Vec<u8> = if swf.starts_with(b"FWS") {
        swf[8..].to_vec()
    } else if swf.starts_with(b"CWS") {
        crate::inflate::swf_uncompressed(swf).ok_or_else(|| "bad zlib SWF body".to_string())?
    } else {
        return Err("not a CWS/FWS SWF".to_string());
    };
    if body.is_empty() {
        return Err("empty SWF body".to_string());
    }
    Ok(body)
}

fn doabc_payloads_from_body(body: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut payloads = Vec::new();
    let nbits = u32::from(body[0] >> 3);
    let rect_bytes = (5 + 4 * nbits).div_ceil(8) as usize;
    let mut pos = rect_bytes + 4;
    while pos + 2 <= body.len() {
        let hdr = u16::from_le_bytes([body[pos], body[pos + 1]]);
        pos += 2;
        let code = u32::from(hdr >> 6);
        let mut length = u64::from(hdr & 0x3f);
        if length == 0x3f {
            if pos + 4 > body.len() {
                return Err("truncated tag header".to_string());
            }
            length = u64::from(u32::from_le_bytes([
                body[pos],
                body[pos + 1],
                body[pos + 2],
                body[pos + 3],
            ]));
            pos += 4;
        }
        let length = usize::try_from(length).map_err(|_| "tag length overflow".to_string())?;
        if pos + length > body.len() {
            return Err("truncated tag".to_string());
        }
        if code == 82 {
            payloads.push(body[pos..pos + length].to_vec());
        }
        pos += length;
        if code == 0 {
            break;
        }
    }
    Ok(payloads)
}

/// Canonical SHA-256 of every DoABC (tag 82) payload of a SWF, in tag
/// order. Supports `CWS` (harness inflate) and `FWS` bodies, mirroring
/// the fabricated tag walk.
///
/// # Errors
/// Returns `Err` for non-SWF input, a truncated tag stream, or any
/// DoABC payload that fails [`doabc_sha256`].
pub fn swf_doabc_sha256(swf: &[u8]) -> Result<Vec<String>, String> {
    let body = swf_body(swf)?;
    let nbits = u32::from(body[0] >> 3);
    let rect_bytes = (5 + 4 * nbits).div_ceil(8) as usize;
    let mut pos = rect_bytes + 4;
    let mut out = Vec::new();
    while pos + 2 <= body.len() {
        let hdr = u16::from_le_bytes([body[pos], body[pos + 1]]);
        pos += 2;
        let code = u32::from(hdr >> 6);
        let mut length = u64::from(hdr & 0x3f);
        if length == 0x3f {
            if pos + 4 > body.len() {
                return Err("truncated tag header".to_string());
            }
            length = u64::from(u32::from_le_bytes([
                body[pos],
                body[pos + 1],
                body[pos + 2],
                body[pos + 3],
            ]));
            pos += 4;
        }
        let length = usize::try_from(length).map_err(|_| "tag length overflow".to_string())?;
        if pos + length > body.len() {
            return Err("truncated tag".to_string());
        }
        if code == 82 {
            out.push(doabc_sha256(&body[pos..pos + length])?);
        }
        pos += length;
        if code == 0 {
            break;
        }
    }
    Ok(out)
}
