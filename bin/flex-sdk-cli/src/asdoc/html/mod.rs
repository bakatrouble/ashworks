#![expect(
    clippy::format_push_string,
    reason = "emitter assembly mirrors the reference Java StringBuilder appends"
)]
//! Simple HTML pages (no XSL/templates — the reference template set
//! is deferred; see crate docs).
//!
//! Page set mirrors the reference names where practical:
//! `index.html`, `class-summary.html`, `package-summary.html`,
//! `<pkg>/package-detail.html`, `<pkg>/<Type>.html`. Deterministic:
//! no timestamps, sorted summaries. Only public types get pages and
//! only public/protected non-`@private` members are listed (internal
//! types get no page in the reference either).

pub mod summary;
pub mod type_page;

use std::path::{Path, PathBuf};

use crate::asdoc::model::{DocComment, Document, PackageDef, TypeDef};
/// Options taken from the CLI (`-main-title`, `-window-title`, `-footer`).
#[derive(Clone, Debug, Default)]
pub struct HtmlOptions {
    pub main_title: String,
    pub window_title: String,
    pub footer: String,
}

impl HtmlOptions {
    #[must_use]
    pub fn title(&self) -> &str {
        if !self.window_title.is_empty() {
            &self.window_title
        } else if !self.main_title.is_empty() {
            &self.main_title
        } else {
            "API Documentation"
        }
    }
}

/// Write all HTML pages under `output`. `Err` is a display line.
pub fn emit_html(doc: &Document, output: &Path, opts: &HtmlOptions) -> Result<(), String> {
    let public_types: Vec<(&PackageDef, &TypeDef)> = doc
        .packages
        .iter()
        .flat_map(|pkg| {
            pkg.types
                .iter()
                .filter(|ty| ty.is_public())
                .map(move |ty| (pkg, ty))
        })
        .collect();
    write_page(
        output,
        "index.html",
        &summary::index_page(doc, &public_types, opts),
    )?;
    write_page(
        output,
        "class-summary.html",
        &summary::class_summary_page(&public_types, opts),
    )?;
    write_page(
        output,
        "package-summary.html",
        &summary::package_summary_page(doc, opts),
    )?;
    for pkg in &doc.packages {
        let dir = package_dir(output, &pkg.name);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        write_page(
            &dir,
            "package-detail.html",
            &summary::package_page(pkg, opts),
        )?;
    }
    for (pkg, ty) in &public_types {
        let dir = package_dir(output, &pkg.name);
        write_page(
            &dir,
            &format!("{}.html", ty.name),
            &type_page::type_page(ty, opts),
        )?;
    }
    Ok(())
}

fn write_page(dir: &Path, name: &str, html: &str) -> Result<(), String> {
    let path: PathBuf = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(&path, html).map_err(|e| format!("{}: {e}", path.display()))
}

fn package_dir(output: &Path, package: &str) -> PathBuf {
    if package.is_empty() {
        return output.to_path_buf();
    }
    package
        .split('.')
        .fold(output.to_path_buf(), |acc, seg| acc.join(seg))
}

fn type_href(output_pkg: &str, ty: &TypeDef) -> String {
    if output_pkg.is_empty() {
        format!("{}.html", ty.name)
    } else {
        let path = output_pkg.replace('.', "/");
        format!("{path}/{}.html", ty.name)
    }
}

fn page(title: &str, body: &str, opts: &HtmlOptions) -> String {
    let footer = if opts.footer.is_empty() {
        String::new()
    } else {
        format!("<hr/><p>{}</p>", esc(&opts.footer))
    };
    format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"/><title>{}</title></head><body>\n{}\n{footer}</body></html>\n",
        esc(title),
        body
    )
}

fn tags_html(doc: &DocComment) -> String {
    let mut out = String::new();
    let mut shown = false;
    for tag in &doc.tags {
        if matches!(
            tag.name.as_str(),
            "param" | "return" | "private" | "internal"
        ) {
            continue;
        }
        if !shown {
            out.push_str("<dl>\n");
            shown = true;
        }
        out.push_str(&format!(
            "<dt>{}</dt><dd>{}</dd>\n",
            esc(&tag.name),
            esc(&tag.value)
        ));
    }
    if shown {
        out.push_str("</dl>\n");
    }
    out
}

fn metadata_text(meta: &crate::asdoc::model::Metadata) -> String {
    if meta.args.is_empty() {
        return meta.name.clone();
    }
    let args: Vec<String> = meta
        .args
        .iter()
        .map(|arg| match &arg.key {
            Some(key) => format!("{key}=\"{}\"", arg.value),
            None => format!("\"{}\"", arg.value),
        })
        .collect();
    format!("{}({})", meta.name, args.join(", "))
}

fn paragraphs(description: &str) -> String {
    if description.trim().is_empty() {
        return String::new();
    }
    description
        .split("\n\n")
        .fold(String::new(), |mut acc, para| {
            acc.push_str(&format!("<p>{}</p>\n", esc(para).replace('\n', "<br/>")));
            acc
        })
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

fn esc(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
