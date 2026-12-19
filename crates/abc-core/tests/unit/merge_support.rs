//! Shared builders for the merge unit tests (moved from
//! `crates/abc/src/merge/tests.rs`): assemble ABC images through the
//! public `abc-core` API only, and cross-check every merged blob with the
//! Ruffle AVM2 reader plus our own byte-exact round-trip.
//!
//! A trimmed copy of the shared builders lives in
//! `crates/abc-emit/tests/unit/merge_support.rs` (FLEX-288 split);
//! keep the shared builders in sync by hand.

use abc_core::constant_pool::ConstantPool;
use abc_core::reader::Writer;

/// Trait metadata flag (high nibble), mirroring the ABC format.
pub(crate) const TRAIT_FLAG_METADATA: u8 = 0x04;
/// Method flag for optional parameters, mirroring the ABC format.
pub(crate) const METHOD_HAS_OPTIONAL: u8 = 0x08;

/// Constant pool with dummy index 0 in every section.
pub(crate) fn pool(
    strings: &[&str],
    namespaces: &[(u8, u32)],
    nssets: &[Vec<u32>],
    multinames: Vec<abc_core::constant_pool::Multiname>,
    ints: &[i32],
) -> ConstantPool {
    let mut s = vec![Vec::new()];
    s.extend(strings.iter().map(|x| x.as_bytes().to_vec()));
    let mut ns = vec![(0u8, 0u32)];
    ns.extend_from_slice(namespaces);
    let mut sets = vec![Vec::new()];
    sets.extend(nssets.iter().cloned());
    let mut mn = vec![abc_core::constant_pool::Multiname::QName { ns: 0, name: 0 }];
    mn.extend(multinames);
    let mut ii = vec![0i32];
    ii.extend_from_slice(ints);
    ConstantPool {
        ints: ii,
        uints: vec![0],
        doubles: vec![0],
        decimals: None,
        strings: s,
        namespaces: ns,
        ns_sets: sets,
        multinames: mn,
    }
}

pub(crate) fn write_trait_bytes(w: &mut Writer, name: u32, kind: u8, a: u32, b: u32, md: &[u32]) {
    w.write_u30(name);
    w.write_u8(kind);
    match kind & 0x0f {
        0x00 | 0x06 => {
            w.write_u30(a);
            w.write_u30(b);
            w.write_u30(0);
        }
        0x01..=0x05 => {
            w.write_u30(a);
            w.write_u30(b);
        }
        _ => unreachable!(),
    }
    if (kind >> 4) & TRAIT_FLAG_METADATA != 0 {
        w.write_u30(u32::try_from(md.len()).unwrap());
        for m in md {
            w.write_u30(*m);
        }
    }
}

/// Test-only spec types (keep `assemble` signatures readable).
pub(crate) type MethodSpec = (Vec<u32>, u32, u32, u8, Vec<(u32, u8)>);
pub(crate) type MetaSpec = (u32, Vec<u32>, Vec<u32>);
pub(crate) type TraitSpec = (u32, u8, u32, u32, Vec<u32>);
pub(crate) type ScriptSpec = (u32, Vec<TraitSpec>);
pub(crate) type BodySpec = (u32, Vec<u8>);

fn write_count(w: &mut Writer, len: usize) {
    w.write_u30(u32::try_from(len).unwrap());
}

/// Assemble a whole ABC from parts.
#[expect(
    clippy::too_many_arguments,
    reason = "test-only builder: one slice per ABC section keeps call sites readable"
)]
pub(crate) fn assemble(
    pool: &ConstantPool,
    methods: &[MethodSpec],
    metadata: &[MetaSpec],
    scripts: &[ScriptSpec],
    bodies: &[BodySpec],
) -> Vec<u8> {
    assemble_minor(16, pool, methods, metadata, scripts, bodies)
}

/// `assemble` with an explicit minor version and decimal pool section.
#[expect(
    clippy::too_many_arguments,
    reason = "test-only builder: one slice per ABC section keeps call sites readable"
)]
pub(crate) fn assemble_minor(
    minor: u16,
    pool: &ConstantPool,
    methods: &[MethodSpec],
    metadata: &[MetaSpec],
    scripts: &[ScriptSpec],
    bodies: &[BodySpec],
) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u16(minor);
    w.write_u16(46);
    pool.encode(&mut w);
    write_count(&mut w, methods.len());
    for (params, ret, name, flags, optional) in methods {
        write_count(&mut w, params.len());
        w.write_u30(*ret);
        for p in params {
            w.write_u30(*p);
        }
        w.write_u30(*name);
        w.write_u8(*flags);
        if flags & METHOD_HAS_OPTIONAL != 0 {
            write_count(&mut w, optional.len());
            for (v, k) in optional {
                w.write_u30(*v);
                w.write_u8(*k);
            }
        }
    }
    write_count(&mut w, metadata.len());
    for (name, keys, values) in metadata {
        w.write_u30(*name);
        write_count(&mut w, keys.len());
        for k in keys {
            w.write_u30(*k);
        }
        for v in values {
            w.write_u30(*v);
        }
    }
    w.write_u30(0); // classes
    write_count(&mut w, scripts.len());
    for (init, traits) in scripts {
        w.write_u30(*init);
        write_count(&mut w, traits.len());
        for (name, kind, a, b, md) in traits {
            let kind = if md.is_empty() { *kind } else { *kind | 0x40 };
            write_trait_bytes(&mut w, *name, kind, *a, *b, md);
        }
    }
    write_count(&mut w, bodies.len());
    for (method, code) in bodies {
        w.write_u30(*method);
        w.write_u30(1); // max_stack
        w.write_u30(1); // max_regs
        w.write_u30(0);
        w.write_u30(0);
        write_count(&mut w, code.len());
        w.write_bytes(code);
        w.write_u30(0); // exceptions
        w.write_u30(0); // traits
    }
    w.into_inner()
}

pub(crate) fn u30_bytes(v: u32) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_u30(v);
    w.into_inner()
}

pub(crate) fn pushstring(idx: u32) -> Vec<u8> {
    let mut out = vec![0x2c];
    out.extend(u30_bytes(idx));
    out
}

pub(crate) fn jump(offset: i32) -> Vec<u8> {
    let mut out = vec![0x10];
    let raw = offset.cast_unsigned() & 0xff_ffff;
    out.push((raw & 0xff) as u8);
    out.push(((raw >> 8) & 0xff) as u8);
    out.push(((raw >> 16) & 0xff) as u8);
    out
}

pub(crate) fn ruffle_read(buf: &[u8]) -> swf::avm2::types::AbcFile {
    swf::avm2::read::Reader::new(buf)
        .read()
        .expect("merged ABC must pass the Ruffle AVM2 reader")
}

/// Extract every `DoAbc2` payload from a SWC's `.swf` entries.
pub(crate) fn swc_abcs(swc: &std::path::Path) -> Result<Vec<Vec<u8>>, String> {
    let file = std::fs::File::open(swc).map_err(|e| format!("open: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("zip: {e}"))?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("entry {i}: {e}"))?;
        if !entry
            .name()
            .map_err(|e| format!("entry {i} name: {e}"))?
            .to_ascii_lowercase()
            .ends_with(".swf")
        {
            continue;
        }
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut bytes).map_err(|e| format!("read: {e}"))?;
        drop(entry);
        let buf = swf::decompress_swf(&bytes[..]).map_err(|e| format!("decompress: {e}"))?;
        let movie = swf::parse_swf(&buf).map_err(|e| format!("parse: {e}"))?;
        for tag in &movie.tags {
            if let swf::Tag::DoAbc2(do_abc) = tag {
                out.push(do_abc.data.to_vec());
            }
        }
    }
    Ok(out)
}
