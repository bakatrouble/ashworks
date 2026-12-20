//! Compact signature over the real `asc-frontend` tree — the exact bytes
//! Java's `SignatureEvaluator` emits with `humanReadable == false`, used for
//! `CompilationUnit.signatureChecksum` (and therefore the generated SWC root
//! class name).
//!
//! The mini-AST [`super::render_compact`] predates the full tree and omits
//! function signatures; this renderer mirrors the Java append sequence
//! (implicit `use namespace AS3` + `import __AS3__.vec.Vector`, imports,
//! metadata, class/base/interfaces, member attributes and types).

use ash_asc_parser::ast as A;

use crate::metadata::{attach_with_source, scrape};
use crate::signature::adler32;

/// Tuple of compact text + Adler32 checksum for one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AscSignature {
    pub text: String,
    pub checksum: u32,
}

/// Compact signature of the first package in `program`.
#[must_use]
pub fn signature(program: &A::Program, source: &str) -> AscSignature {
    let text = render(program, source);
    let checksum = adler32(text.as_bytes());
    AscSignature { text, checksum }
}

/// Convenience checksum (the value stored on the unit).
#[must_use]
pub fn checksum(program: &A::Program, source: &str) -> u32 {
    signature(program, source).checksum
}

fn render(program: &A::Program, source: &str) -> String {
    let Some(pkg) = program.packages.first() else {
        return String::new();
    };
    let scraped = scrape(source);
    let mut out = String::from("P");
    out.push_str(pkg.name.as_deref().unwrap_or(""));
    // ASC implicit directives (`Context` defaults for an AS3 compile).
    out.push_str("UAS3I __AS3__.vec.Vector");
    for item in &pkg.items {
        if let A::PackageItem::Import(import) = item {
            out.push_str("I ");
            out.push_str(&import.path.to_string());
        }
    }
    for item in &pkg.items {
        if let A::PackageItem::Stmt(stmt) = item {
            render_stmt(&mut out, stmt, source, &scraped);
        }
    }
    out
}

fn metadata_text(meta: &crate::ast::Metadata) -> String {
    let mut params: Vec<String> = meta
        .args
        .iter()
        .map(|(k, v)| format!("{k}=\"{v}\""))
        .chain(meta.positional.iter().map(|v| format!("\"{v}\"")))
        .collect();
    params.sort();
    if params.is_empty() {
        meta.id.clone()
    } else {
        format!("{}({})", meta.id, params.join(","))
    }
}

fn attach(
    out: &mut String,
    offset: usize,
    source: &str,
    scraped: &[crate::metadata::ScrapedMeta],
) -> bool {
    let metas = attach_with_source(scraped, source, offset);
    if metas.is_empty() {
        return false;
    }
    for meta in &metas {
        out.push_str(&metadata_text(meta));
    }
    true
}

fn attrs_text(attrs: &A::Attrs, inject_internal: bool, trailing_space: bool) -> String {
    let mut sorted: Vec<&str> = attrs.words().map(ash_asc_parser::Symbol::as_str).collect();
    let has_access =
        attrs.has_modifier(A::Modifiers::PUBLIC | A::Modifiers::PRIVATE | A::Modifiers::PROTECTED);
    if inject_internal && !has_access {
        sorted.push("internal");
    }
    sorted.sort_unstable();
    if sorted.is_empty() {
        return String::new();
    }
    let mut out = sorted.join(" ");
    if trailing_space {
        out.push(' ');
    }
    out
}

/// Java `SignatureEvaluator` type-expression print: the last package dot
/// becomes `::` (`flash.display::Sprite`), generic args join with spaces.
fn type_text(ty: &A::TypeRef) -> String {
    let head = ty.head();
    let base = match head.rfind('.') {
        Some(dot) => format!("{}::{}", &head[..dot], &head[dot + 1..]),
        None => head.clone(),
    };
    if ty.args().is_empty() {
        base
    } else {
        let args: Vec<String> = ty.args().iter().map(type_text).collect();
        format!("{base}.<{}>", args.join(" "))
    }
}

fn render_stmt(
    out: &mut String,
    stmt: &A::Stmt,
    source: &str,
    scraped: &[crate::metadata::ScrapedMeta],
) {
    match &stmt.kind {
        A::StmtKind::Class(class) => {
            attach(out, class.span.offset, source, scraped);
            out.push_str(&attrs_text(&class.attrs, false, true));
            out.push('C');
            out.push_str(&class.name);
            if let Some(base) = &class.base {
                out.push_str(" E");
                out.push_str(&type_text(base));
            }
            if !class.interfaces.is_empty() {
                let mut interfaces: Vec<String> = class.interfaces.iter().map(type_text).collect();
                interfaces.sort();
                out.push_str(" I");
                out.push_str(&interfaces.join(" "));
            }
            for member in &class.members {
                render_stmt(out, member, source, scraped);
            }
        }
        A::StmtKind::Interface(interface) => {
            attach(out, interface.span.offset, source, scraped);
            out.push_str(&attrs_text(&interface.attrs, false, true));
            out.push('I');
            out.push_str(&interface.name);
            if !interface.bases.is_empty() {
                let mut bases: Vec<String> = interface.bases.iter().map(type_text).collect();
                bases.sort();
                out.push_str(" E");
                out.push_str(&bases.join(" "));
            }
        }
        A::StmtKind::Var(var) => {
            attach(out, var.span.offset, source, scraped);
            let attrs = attrs_text(&var.attrs, true, false);
            for binding in &var.bindings {
                out.push_str(&attrs);
                out.push(if var.is_const { 'C' } else { 'V' });
                out.push_str(&binding.name);
                if let Some(ty) = &binding.ty {
                    out.push_str(&type_text(ty));
                }
                if binding.init.is_some() {
                    out.push_str("=...");
                }
            }
        }
        A::StmtKind::Function(function) => {
            attach(out, function.span.offset, source, scraped);
            render_function(out, function);
        }
        A::StmtKind::UseNamespace { name, .. } => {
            out.push('U');
            out.push_str(name);
        }
        _ => {}
    }
}

fn render_function(out: &mut String, function: &A::FunctionDef) {
    out.push_str(&attrs_text(&function.attrs, true, false));
    out.push('F');
    if function.is_getter {
        out.push_str("G ");
    } else if function.is_setter {
        out.push_str("S ");
    }
    out.push_str(function.name.as_deref().unwrap_or(""));
    for (index, param) in function.sig.params.iter().enumerate() {
        if param.rest {
            out.push_str("...");
            continue;
        }
        if let Some(ty) = &param.ty {
            out.push_str(&type_text(ty));
        } else {
            out.push('*');
        }
        if param.default.is_some() {
            out.push_str("=...");
        }
        if index + 1 < function.sig.params.len() {
            out.push_str(", ");
        }
    }
    if let Some(ret) = &function.sig.return_type {
        out.push_str(&type_text(ret));
    }
}
