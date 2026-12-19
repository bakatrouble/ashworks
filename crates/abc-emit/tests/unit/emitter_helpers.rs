//! Shared fixtures for the `abc` emitter unit tests (moved from
//! `crates/abc/src/emitter.rs`): emit through the public `abc-emit` API and
//! assert with both the `AbcFile` and Ruffle readers.

use abc_core::UnifiedAbc;
use abc_emit::{EmitStats, Emitter, emit_program};

pub(crate) fn emit_src(src: &str) -> (Vec<u8>, EmitStats) {
    let prog = asc_parser::parser::parse(src).expect("fixture must parse");
    let (bytes, stats) = emit_program(&prog).expect("fixture must emit");
    // Both readers must accept every output.
    UnifiedAbc::round_trip(&bytes).expect("AbcFile must round-trip emitted ABC");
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

/// `(kind, uri, local)` of a QName multiname in a Ruffle pool.
pub(crate) fn qname_parts(
    pool: &swf::avm2::types::ConstantPool,
    idx: swf::avm2::types::Index<swf::avm2::types::Multiname>,
) -> Option<(String, String, String)> {
    use swf::avm2::types::{Multiname, Namespace};
    let str_at = |raw: u32| -> Option<String> {
        let at = usize::try_from(raw.checked_sub(1)?).expect("pool index fits");
        Some(String::from_utf8_lossy(pool.strings.get(at)?).into_owned())
    };
    let mn = pool
        .multinames
        .get(usize::try_from(idx.0.checked_sub(1)?).ok()?)?;
    let (ns_idx, name_idx) = match mn {
        Multiname::QName { namespace, name } | Multiname::QNameA { namespace, name } => {
            (namespace.0, name.0)
        }
        _ => return None,
    };
    let at = usize::try_from(ns_idx.checked_sub(1)?).ok()?;
    let (kind, uri_raw) = match pool.namespaces.get(at)? {
        Namespace::Namespace(s) => ("Namespace", s.0),
        Namespace::Package(s) => ("Package", s.0),
        Namespace::PackageInternal(s) => ("PackageInternal", s.0),
        Namespace::Protected(s) => ("Protected", s.0),
        Namespace::Explicit(s) => ("Explicit", s.0),
        Namespace::StaticProtected(s) => ("StaticProtected", s.0),
        Namespace::Private(s) => ("Private", s.0),
    };
    Some((kind.to_string(), str_at(uri_raw)?, str_at(name_idx)?))
}

/// `(op, kind, uri, local)` for every property call/load/store in the
/// emitted bodies.
pub(crate) fn prop_ops(file: &swf::avm2::types::AbcFile) -> Vec<(String, String, String, String)> {
    use swf::avm2::types::Op as Instruction;
    let pool = &file.constant_pool;
    let mut out = Vec::new();
    for body in &file.method_bodies {
        let mut r = swf::avm2::read::Reader::new(&body.code);
        while let Ok(insn) = r.read_op() {
            let (op, idx) = match insn {
                Instruction::CallProperty { index, .. } => ("call", index),
                Instruction::GetProperty { index } => ("get", index),
                Instruction::SetProperty { index } => ("set", index),
                _ => continue,
            };
            if let Some((kind, uri, local)) = qname_parts(pool, idx) {
                out.push((op.to_string(), kind, uri, local));
            }
        }
    }
    out
}

pub(crate) fn has_op(
    ops: &[(String, String, String, String)],
    op: &str,
    kind: &str,
    uri: &str,
    name: &str,
) {
    assert!(
        ops.iter()
            .any(|(o, k, u, n)| o == op && k == kind && u == uri && n == name),
        "missing {op} QName({kind}({uri:?}):{name}) in {ops:?}"
    );
}

/// Debug-format op sequence of method `name` (`Main/f`) in `bytes`.
pub(crate) fn op_sequence(bytes: &[u8], name: &str) -> Vec<String> {
    use swf::avm2::types::Op as Instruction;
    let file = ruffle_abc(bytes);
    let pool = &file.constant_pool;
    let body = file
        .method_bodies
        .iter()
        .find(|body| {
            let idx = file.methods[body.method.0 as usize].name.0;
            idx != 0 && String::from_utf8_lossy(&pool.strings[idx as usize - 1]) == name
        })
        .unwrap_or_else(|| panic!("method {name} present"));
    let mut r = swf::avm2::read::Reader::new(&body.code);
    let mut ops = Vec::new();
    while let Ok(insn) = r.read_op() {
        match insn {
            Instruction::PushByte { value } => ops.push(format!("pushbyte {value}")),
            Instruction::CoerceA => ops.push("coerce_a".to_string()),
            Instruction::SetLocal { index } => ops.push(format!("setlocal {index}")),
            Instruction::GetLocal { index } => ops.push(format!("getlocal {index}")),
            Instruction::Kill { index } => ops.push(format!("kill {index}")),
            Instruction::Jump { offset } => ops.push(format!("jump {offset}")),
            Instruction::Label => ops.push("label".to_string()),
            Instruction::Pop => ops.push("pop".to_string()),
            Instruction::PopScope => ops.push("popscope".to_string()),
            Instruction::ReturnValue => ops.push("returnvalue".to_string()),
            Instruction::ReturnVoid => ops.push("returnvoid".to_string()),
            Instruction::LookupSwitch { .. } => ops.push("lookupswitch".to_string()),
            other => ops.push(format!("{other:?}")),
        }
    }
    ops
}

/// Assert `seq` appears as a consecutive subsequence of `ops`.
pub(crate) fn assert_subsequence(ops: &[String], seq: &[&str], what: &str) {
    let found = ops
        .windows(seq.len())
        .any(|w| w.iter().map(String::as_str).eq(seq.iter().copied()));
    assert!(found, "{what}: expected {seq:?} in {ops:?}");
}

/// Emit a one-method fixture and return the ABC bytes for `Main/f`.
pub(crate) fn emit_f_body(body: &str) -> Vec<u8> {
    let src = format!(
        "package {{\npublic class Main {{\npublic function g():void {{}}\n{body}\npublic function Main() {{}}\n}}\n}}\n"
    );
    let prog = asc_parser::parser::parse(&src).expect("fixture must parse");
    let mut em = Emitter::new();
    em.set_debug(true);
    em.emit_program(&prog).expect("fixture must emit");
    em.finish()
}
