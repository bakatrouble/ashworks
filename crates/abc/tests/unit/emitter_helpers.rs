//! Shared fixtures for the `abc` emitter unit tests (moved from
//! `crates/abc/src/emitter.rs`): emit through the public `abc` API and
//! assert with both the `AbcFile` and Ruffle readers.

use abc::{emit_program, AbcFile, EmitStats};

pub(crate) fn emit_src(src: &str) -> (Vec<u8>, EmitStats) {
    let prog = asc_frontend::parser::parse(src).expect("fixture must parse");
    let (bytes, stats) = emit_program(&prog).expect("fixture must emit");
    // Both readers must accept every output.
    AbcFile::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
    swf::avm2::read::Reader::new(&bytes)
        .read()
        .expect("Ruffle AVM2 reader must accept emitted ABC");
    (bytes, stats)
}

pub(crate) fn ruffle_abc(bytes: &[u8]) -> swf::avm2::types::AbcFile {
    swf::avm2::read::Reader::new(bytes)
        .read()
        .expect("ruffle read")
}

/// Resolve a Ruffle multiname to a dotted QName for assertions
/// (`pkg.Class`, top-level `Class`). Ruffle pools are 0-based while
/// indices are raw file indices (`0` = absent).
pub(crate) fn ruffle_dotted(
    pool: &swf::avm2::types::ConstantPool,
    mn: &swf::avm2::types::Multiname,
) -> Option<String> {
    use swf::avm2::types::{Multiname, Namespace};
    fn str_at(pool: &swf::avm2::types::ConstantPool, raw: u32) -> Option<String> {
        if raw == 0 {
            return None;
        }
        let at = usize::try_from(raw - 1).expect("pool fits");
        Some(String::from_utf8_lossy(pool.strings.get(at)?).into_owned())
    }
    let (ns_raw, name_raw) = match mn {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            (namespace.0, name.0)
        }
        Multiname::Multiname {
            namespace_set,
            name,
        } => {
            let at = usize::try_from(namespace_set.0).expect("pool fits");
            // Namespace-set entries are raw namespace indices.
            let first = pool.namespace_sets.get(at.checked_sub(1)?)?.first()?;
            (first.0, name.0)
        }
        _ => return None,
    };
    let name = str_at(pool, name_raw)?;
    let at = usize::try_from(ns_raw).expect("pool fits");
    let uri = match pool.namespaces.get(at.checked_sub(1)?)? {
        Namespace::Package(uri)
        | Namespace::Namespace(uri)
        | Namespace::PackageInternal(uri)
        | Namespace::Protected(uri)
        | Namespace::StaticProtected(uri)
        | Namespace::Explicit(uri)
        | Namespace::Private(uri) => str_at(pool, uri.0).unwrap_or_default(),
    };
    Some(if uri.is_empty() {
        name
    } else {
        format!("{uri}.{name}")
    })
}

/// First `<Script>` block of an MXML file (`<Script>`, `<mx:Script>` or
/// `<s:Script>`), CDATA wrappers stripped.
pub(crate) fn extract_mxml_script(src: &str) -> Option<String> {
    for open in ["<fx:Script>", "<mx:Script>", "<s:Script>", "<Script>"] {
        if let Some(start) = src.find(open) {
            let body_start = start + open.len();
            let close = open.replace('<', "</");
            let end = src[body_start..].find(&close)?;
            let mut body = src[body_start..body_start + end].to_string();
            if let Some(s) = body.strip_prefix("<![CDATA[") {
                body = s.to_string();
            }
            if let Some(s) = body.strip_suffix("]]>") {
                body = s.to_string();
            }
            return Some(body);
        }
    }
    None
}
