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
    match abc::AbcFile::decode(abc) {
        Ok(file) => {
            let _ = writeln!(
                out,
                "// abc minor={} major={} methods={} strings={}",
                file.minor,
                file.major,
                file.counts.methods,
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
        let name = pkg.name.clone().unwrap_or_default();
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
    match stmt {
        Stmt::Block(_) => "statementlist",
        Stmt::Empty => "empty",
        Stmt::Expr(_) => "expression",
        Stmt::Var(_) => "var",
        Stmt::Function(_) => "function",
        Stmt::Class(_) => "class",
        Stmt::Interface(_) => "interface",
        Stmt::Import(_) => "import",
        Stmt::Include(_) => "include",
        Stmt::UseNamespace { .. } => "use namespace",
        Stmt::NamespaceDef { .. } => "namespace",
        Stmt::Return { .. } => "return",
        Stmt::If { .. } => "if",
        Stmt::While { .. } => "while",
        Stmt::For { .. } | Stmt::ForIn { .. } => "for",
        Stmt::Try { .. } => "try",
        _ => "statement",
    }
}

/// `.xml` doc content (`MetaDataEvaluator` subset): `<field>`
/// entries for var/const definitions with a best-effort
/// `defaultValue`. Class/interface/function doc shapes are not
/// reproduced (documented gap).
#[must_use]
pub fn doc_xml(program: &Program, scriptname: &str) -> String {
    let mut out = String::from("<asdoc>\n\n");
    let mut fields: Vec<String> = Vec::new();
    collect_fields(&program.statements, scriptname, &mut fields);
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                collect_fields(std::slice::from_ref(stmt.as_ref()), scriptname, &mut fields);
            }
        }
    }
    for field in fields {
        out.push_str(&field);
    }
    out.push_str("</asdoc>\n");
    out
}

fn collect_fields(stmts: &[Stmt], scriptname: &str, fields: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Var(def) => {
                for binding in &def.bindings {
                    let default_value = match &binding.init {
                        Some(expr) => literal_default(expr),
                        None => String::new(),
                    };
                    let is_const = if def.is_const { "true" } else { "false" };
                    fields.push(field_element(
                        &binding.name,
                        &format!("{scriptname}.as$0:{}", binding.name),
                        is_const,
                        &default_value,
                    ));
                }
            }
            Stmt::Block(inner) => collect_fields(inner, scriptname, fields),
            _ => {}
        }
    }
}

/// One `<field>` doc entry via genco-xml (single-quoted attrs
/// matching the manual shape; raw `"\n"` body reproduces the
/// `>\n</field>` layout). Deltas vs the manual string are
/// DOM-equal: the trailing space before `>` is gone and
/// attribute values are escaped (previously raw — a default
/// containing `'` produced malformed XML). The manual string
/// stays as fallback. See `docs/workflow/genco-census.md`.
fn field_element(name: &str, fullname: &str, is_const: &str, default_value: &str) -> String {
    let fallback = format!(
        "<field name='{name}' fullname='{fullname}' type='' isStatic='false' isConst='{is_const}' defaultValue='{default_value}' >\n</field>\n"
    );
    let attrs = [
        genco_xml::Attribute {
            name: "name",
            value: name,
        },
        genco_xml::Attribute {
            name: "fullname",
            value: fullname,
        },
        genco_xml::Attribute {
            name: "type",
            value: "",
        },
        genco_xml::Attribute {
            name: "isStatic",
            value: "false",
        },
        genco_xml::Attribute {
            name: "isConst",
            value: is_const,
        },
        genco_xml::Attribute {
            name: "defaultValue",
            value: default_value,
        },
    ];
    let mut body = genco_xml::Tokens::new();
    body.append("\n".to_string());
    let element = genco_xml::Element::tokens("field", &attrs, &body);
    let options = genco_xml::FormatOptions {
        attribute_quote: genco_xml::AttributeQuote::Single,
        ..genco_xml::FormatOptions::default()
    };
    options
        .format(&element)
        .map_or(fallback, |rendered| format!("{rendered}\n"))
}

fn literal_default(expr: &asc_frontend::ast::Expr) -> String {
    use asc_frontend::ast::ExprKind;
    match &expr.kind {
        ExprKind::Number(text) | ExprKind::Str(text) => text.clone(),
        ExprKind::Bool(value) => value.to_string(),
        _ => String::new(),
    }
}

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
