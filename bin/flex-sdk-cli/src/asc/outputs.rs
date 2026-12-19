//! Secondary outputs: `.exe` projector, `.il` dump, `.p` parse-tree
//! dump, `.xml` doc file, and the `-o`/`-o2` optimizer handling.
//!
//! The `.il`/`.p` contents are the port's own renderings (the
//! Java `ActionBlockEmitter.il_str` / `NodePrinter` texts have no
//! asc-frontend equivalent yet — see the gap notes in
//! `docs/workflow/small-tools.md`); file presence and the stderr
//! summaries match the reference.

use std::fmt::Write as _;
use std::path::Path;

use asc_frontend::ast::StmtKind;
use asc_frontend::ast::{PackageItem, Program, Stmt};

/// `Compiler.createProjector`: exe bytes + abc + 8-byte trailer.
#[must_use]
pub fn projector_bytes(exe: &[u8], abc: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(exe.len() + abc.len() + 8);
    out.extend_from_slice(exe);
    out.extend_from_slice(abc);
    let len = u32::try_from(abc.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&[0x56, 0x34, 0x12, 0xFA]);
    out.extend_from_slice(&len.to_le_bytes());
    out
}

/// `.il` content: ABC header summary plus a hex dump (the port has
/// no `ActionBlockEmitter.il_str` equivalent).
#[must_use]
pub fn il_dump(abc: &[u8], machinecode: bool) -> String {
    let mut out = String::new();
    if machinecode {
        out.push_str("// asc-cli .il dump (machinecode requested; Java ActionBlockEmitter text not available)\n");
    } else {
        out.push_str("// asc-cli .il dump (intermediate code requested; Java ActionBlockEmitter text not available)\n");
    }
    match abc::UnifiedAbc::decode(abc) {
        Ok(file) => {
            let _ = writeln!(
                out,
                "// abc minor={} major={} methods={} strings={}",
                file.minor,
                file.major,
                file.counts().methods,
                file.pool.strings.len()
            );
            for (index, bytes) in file.pool.strings.iter().enumerate() {
                let text = String::from_utf8_lossy(bytes);
                let _ = writeln!(out, "//   str[{}] {:?}", index + 1, text);
            }
        }
        Err(_) => {
            out.push_str("// abc decode failed; raw bytes follow\n");
        }
    }
    for (row, chunk) in abc.chunks(16).enumerate() {
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
        let _ = writeln!(out, "{:08x}  {}", row * 16, hex.join(" "));
    }
    out
}

/// `.p` content: a one-line-per-item rendering of the parsed
/// program (no `NodePrinter` equivalent in asc-frontend yet).
#[must_use]
pub fn parse_tree_dump(program: &Program) -> String {
    let mut out = String::from("program\n  statementlist\n");
    for pkg in &program.packages {
        let name = pkg.name.map_or_default(|s| s.to_string());
        let _ = writeln!(out, "    package {name}");
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                let _ = writeln!(out, "      {}", stmt_kind_name(stmt));
            }
        }
    }
    for stmt in &program.statements {
        let _ = writeln!(out, "    {}", stmt_kind_name(stmt));
    }
    out
}

fn stmt_kind_name(stmt: &Stmt) -> &'static str {
    match &stmt.kind {
        StmtKind::Block(_) => "statementlist",
        StmtKind::Empty => "empty",
        StmtKind::Expr(_) => "expression",
        StmtKind::Var(_) => "var",
        StmtKind::Function(_) => "function",
        StmtKind::Class(_) => "class",
        StmtKind::Interface(_) => "interface",
        StmtKind::Import(_) => "import",
        StmtKind::Include(_) => "include",
        StmtKind::UseNamespace { .. } => "use namespace",
        StmtKind::NamespaceDef { .. } => "namespace",
        StmtKind::Return { .. } => "return",
        StmtKind::If { .. } => "if",
        StmtKind::While { .. } => "while",
        StmtKind::For { .. } | StmtKind::ForIn { .. } => "for",
        StmtKind::Try { .. } => "try",
        _ => "statement",
    }
}

// `.xml` doc content lives in `crate::asc::doc` (MetaDataEvaluator walk).

/// `-o` legacy optimizer (`macromedia.abc.Optimizer`): runs the
/// abc crate's conservative passes with whole-file fallback.
#[must_use]
pub fn optimize_abc(abc: &[u8]) -> Vec<u8> {
    let config = abc::optimizer::OptimizeConfig::new(true);
    match config.optimize_reported(abc) {
        Ok((bytes, _)) => bytes,
        Err(_) => abc.to_vec(),
    }
}

/// Whether an `-o2` config name passes `GlobalOptimizer`'s
/// validation switch. The plain known names (`-QUIET` etc.) set
/// flags but fall through to the unknown-config throw (the Java
/// switch has no `continue` for them); only `-plugin` and
/// `-name:option` plugin forms avoid the throw.
#[must_use]
pub fn o2_passes_validation(name: &str) -> bool {
    name.eq_ignore_ascii_case("-plugin") || (name.starts_with('-') && name.contains(':'))
}

/// Plugin name of a `-name:option` o2 config (for the
/// no-plugin-loaded path).
#[must_use]
pub fn o2_plugin_name(name: &str) -> Option<String> {
    if name.starts_with('-') && name.contains(':') {
        let delim = name.find(':')?;
        Some(name[1..delim].to_string())
    } else {
        None
    }
}

/// Parent directory of `path` as the reference computes it
/// (`File.getCanonicalPath().getParent()`, absolute-path fallback).
#[must_use]
pub fn canonical_parent(path: &Path) -> String {
    match path.canonicalize() {
        Ok(abs) => abs
            .parent()
            .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
        Err(_) => std::env::current_dir()
            .ok()
            .and_then(|cwd| {
                let joined = if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    cwd.join(path)
                };
                joined.parent().map(|p| p.to_string_lossy().into_owned())
            })
            .unwrap_or_default(),
    }
}
