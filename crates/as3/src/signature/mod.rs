//! Signature pass — incremental-build fingerprints.
//!
//! Java: `SignatureExtension` (parse1 + generate) + `SignatureEvaluator`
//! (`flex2/compiler/as3/SignatureExtension.java`,
//! `SignatureEvaluator.java`, `SignatureRules.java`).
//!
//! Behavior ported:
//! - parse1 always runs `generateSignature` over the untouched tree and
//!   stores an Adler32 checksum on the unit — even when `.sig` files are
//!   not written (Java: `doSignatureGeneration` is unconditional; only
//!   the file dump is gated on `keepGeneratedSignatures`).
//! - The evaluator reads like the Java one: one top-level definition per
//!   file, private members / method bodies / out-of-package defs ignored,
//!   attributes / `implements` lists / metadata params sorted
//!   canonically, initializer presence kept as `=...`, imports and
//!   namespace values kept, `config namespace` dropped.
//! - Machine (compact) form when `keep_signatures == false`, human
//!   readable form when `.sig` files are kept (Java passes
//!   `keepGeneratedSignatures` as the evaluator's `humanReadable` flag).
//! - File naming mirrors `doSignatureGeneration`:
//!   `<pkg_underscored>_<src>.sig` under `signature_directory`.
//! - generate surfaces a stored write-failure warning only (Java logs the
//!   `KeepGeneratedSignatureFileWritingFailed` warning at codegen time).
//!
//! The compact checksum over the full ASC tree (function signatures and
//! implicit `AS3`/`Vector` directives included) lives in [`asc`]; the mini
//! AST's [`render_compact`] is the pre-lowering subset used by pass tests.

pub mod asc;

use crate::ast::{ClassDef, Member, Metadata, Program};
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;
use std::fmt::Write;

/// Mirrors `SignatureExtension` statics + `init(CompilerConfiguration)`.
#[derive(Debug, Clone)]
pub struct SignatureConfig {
    /// `compiler.keep-generated-signatures`.
    pub keep_signatures: bool,
    /// `compiler.signature-directory` (default `generated-signatures`).
    pub signature_directory: String,
}

impl Default for SignatureConfig {
    fn default() -> Self {
        Self {
            keep_signatures: false,
            signature_directory: "generated-signatures".into(),
        }
    }
}

/// One computed fingerprint. Mirrors the stored `unit.signatureChecksum`
/// plus the (optionally written) `.sig` text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassSignature {
    pub class_name: String,
    pub text: String,
    pub checksum: u32,
    pub human_readable: bool,
}

/// Adler32 (zlib) checksum. Mirrors `SignatureExtension.computeChecksum`
/// (`java.util.zip.Adler32`); hand-rolled so the crate stays dependency-free.
#[must_use]
pub fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in bytes {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

/// `.sig` file name for `(package, source-file-stem)`, mirroring
/// `doSignatureGeneration`: `pkg.replace('.', "_") + "_" + src + ".sig"`.
#[must_use]
pub fn sig_file_name(package: &str, src_stem: &str) -> String {
    let pkg = package.replace('.', "_");
    if pkg.is_empty() {
        format!("{src_stem}.sig")
    } else {
        format!("{pkg}_{src_stem}.sig")
    }
}

fn sorted_params(m: &Metadata) -> String {
    let mut parts: Vec<String> = m
        .args
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .chain(m.positional.iter().cloned())
        .collect();
    parts.sort();
    if parts.is_empty() {
        String::new()
    } else {
        format!("({})", parts.join(","))
    }
}

fn member_sig(m: &Member, human: bool) -> Option<String> {
    match m {
        Member::Var(v) => {
            if !v.is_public() {
                return None; // private members are not part of the signature
            }
            let kind = if human { "var " } else { "V" };
            let init = if v.initializer.is_some() { "=..." } else { "" };
            Some(format!("{kind}{}:{ty}{init}", v.name, ty = v.ty))
        }
        Member::Getter(g) => {
            if !g.is_public() {
                return None;
            }
            Some(if human {
                format!("function get {}:{}", g.name, g.ty)
            } else {
                format!("G {}:{}", g.name, g.ty)
            })
        }
        Member::Setter(s) => {
            if !s.is_public() {
                return None;
            }
            Some(if human {
                format!("function set {}:{}", s.name, s.ty)
            } else {
                format!("S {}:{}", s.name, s.ty)
            })
        }
        Member::Method(_) => None, // method bodies are entirely omitted
    }
}

/// Compact machine signature for one class (Java `humanReadable == false`).
#[must_use]
pub fn render_compact(class: &ClassDef, package: &str) -> String {
    let mut out = String::from("P");
    out.push_str(package);
    out.push('C');
    out.push_str(&class.name);
    if let Some(base) = &class.super_class {
        out.push('E');
        out.push_str(base);
    }
    if !class.interfaces.is_empty() {
        let mut ifaces = class.interfaces.clone();
        ifaces.sort();
        out.push('I');
        out.push_str(&ifaces.join(" "));
    }
    for m in &class.metadata {
        let _ = write!(out, "[{}{}]", m.id, sorted_params(m));
    }
    let mut imports = class.imports.clone();
    imports.sort();
    for i in imports {
        let _ = write!(out, "I{i}");
    }
    for member in &class.members {
        if let Some(s) = member_sig(member, false) {
            out.push_str(&s);
        }
    }
    out
}

/// Human-readable signature (Java `humanReadable == true`, the `.sig` text).
#[must_use]
pub fn render_readable(class: &ClassDef, package: &str) -> String {
    let mut out = format!("package {package}\n{{\n");
    let _ = write!(out, "    class {}", class.name);
    if let Some(base) = &class.super_class {
        let _ = write!(out, " extends {base}");
    }
    if !class.interfaces.is_empty() {
        let mut ifaces = class.interfaces.clone();
        ifaces.sort();
        let _ = write!(out, " implements {}", ifaces.join(", "));
    }
    out.push('\n');
    for m in &class.metadata {
        let _ = writeln!(out, "    [{}{}]", m.id, sorted_params(m));
    }
    let mut imports = class.imports.clone();
    imports.sort();
    for i in imports {
        let _ = writeln!(out, "    import {i}");
    }
    for member in &class.members {
        if let Some(s) = member_sig(member, true) {
            let _ = writeln!(out, "    {s}");
        }
    }
    out.push_str("}\n");
    out
}

/// Java `SignatureExtension` (+`SignatureEvaluator`).
pub struct SignatureExtension {
    pub config: SignatureConfig,
    pub signatures: HashMap<String, ClassSignature>,
    pending_warning: Option<String>,
}

impl SignatureExtension {
    #[must_use]
    pub fn new(config: SignatureConfig) -> Self {
        Self {
            config,
            signatures: HashMap::new(),
            pending_warning: None,
        }
    }

    /// Records a `.sig` file write failure, surfaced at generate time.
    /// Mirrors `KeepGeneratedSignatureFileWritingFailed`.
    pub fn note_write_failure(&mut self, sig_name: impl Into<String>) {
        self.pending_warning = Some(format!(
            "failed to write signature file {}",
            sig_name.into()
        ));
    }
}

impl Default for SignatureExtension {
    fn default() -> Self {
        Self::new(SignatureConfig::default())
    }
}

impl Extension for SignatureExtension {
    fn slot(&self) -> Slot {
        Slot::Signature
    }
    fn parse1(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        // Must run before any tree rewrite: Java registers this first and
        // `generateSignature` walks the untouched syntax tree.
        for class in &program.classes {
            let pkg = if class.package.is_empty() {
                ""
            } else {
                class.package.as_str()
            };
            let text = if self.config.keep_signatures {
                render_readable(class, pkg)
            } else {
                render_compact(class, pkg)
            };
            let checksum = adler32(text.as_bytes());
            self.signatures.insert(
                class.name.clone(),
                ClassSignature {
                    class_name: class.name.clone(),
                    text,
                    checksum,
                    human_readable: self.config.keep_signatures,
                },
            );
        }
        vec![]
    }
    fn generate(
        &mut self,
        _program: &mut Program,
        _types: &HashMap<String, ClassInfo>,
    ) -> Vec<Diag> {
        // Java only surfaces signature warnings at codegen, and only the
        // interesting ones; the debug-gated warning log is the port.
        self.pending_warning
            .take()
            .map_or_default(|w| vec![Diag::warn(w)])
    }
}
