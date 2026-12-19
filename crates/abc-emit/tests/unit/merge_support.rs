//! Shared builders for the merge unit tests (moved from
//! `crates/abc/src/merge/tests.rs`): assemble ABC images through the
//! public `abc-core` API only, and cross-check every merged blob with the
//! Ruffle AVM2 reader plus our own byte-exact round-trip.
//!
//! Trimmed copy of `crates/abc-core/tests/unit/merge_support.rs`
//! (FLEX-288 split): only the builders this suite's
//! `merge_peephole` / `probe_decimal` tests use. Keep the shared
//! builders in sync by hand.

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
#[allow(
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
#[allow(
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
