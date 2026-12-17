// Build script for `flex-localization`: parses the vendored
// `catalog/<locale>/*_<locale>.properties` files and (re)generates the
// checked-in Rust catalogs `src/catalog_<locale>.generated.rs`.
//
// Source of truth is always the `.properties` files. NEVER hand-edit the
// generated files: they carry a `DO NOT EDIT` header and are rewritten on
// every build whose catalog inputs changed (`cargo:rerun-if-changed`).
//
// Layout: `catalog/en/` holds the 15 English bundles (incl. the two
// en-only ones, `extensions` + `OEMException`); every other
// `catalog/<locale>/` holds the 13 fully-translated bundles for that
// locale. Files are parsed with the same Java `.properties` rules as the
// English catalog (ISO-8859-1 bytes, `\uXXXX` escapes, `\` continuations):
// all non-English files are ASCII-safe with `\uXXXX` escapes, so the
// byte→char mapping stays exact.
//
// The generated lookup is a sorted `&[(&str, &str)]` table probed with
// `binary_search` (never a `match`): many locales share identical
// templates for different keys, which a `match` reports as
// `match_same_arms`, while the table keeps lookups at the same
// `O(log n)` complexity with no per-key arms at all.

use genco::prelude::*;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    if let Err(error) = run() {
        panic!("flex-localization: {error}");
    }
}

fn run() -> Result<(), String> {
    let manifest = PathBuf::from(
        env::var("CARGO_MANIFEST_DIR").map_err(|error| format!("CARGO_MANIFEST_DIR: {error}"))?,
    );
    let catalog_root = manifest.join("catalog");
    println!("cargo:rerun-if-changed={}", catalog_root.display());

    let mut locales: Vec<String> = fs::read_dir(&catalog_root)
        .map_err(|error| format!("catalog/ missing: {error}"))?
        .filter_map(|entry| {
            entry
                .ok()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
        })
        .filter(|name| catalog_root.join(name).is_dir())
        .collect();
    locales.sort();
    if !locales.contains(&"en".to_owned()) {
        return Err("catalog/en missing".to_owned());
    }

    for locale in &locales {
        let entries = parse_locale(&catalog_root, locale)?;
        emit_locale(&manifest, locale, &entries)?;
    }
    Ok(())
}

/// Parse every `*_<locale>.properties` file in `catalog/<locale>/` into
/// fully-qualified `<bundle>.<key>` → template entries.
fn parse_locale(
    catalog_root: &Path,
    locale: &str,
) -> Result<(usize, BTreeMap<String, String>), String> {
    let dir = catalog_root.join(locale);
    let suffix = format!("_{locale}.properties");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map_err(|error| format!("catalog/{locale} missing: {error}"))?
        .filter_map(|entry| {
            entry
                .ok()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
        })
        .filter(|name| name.ends_with(&suffix))
        .collect();
    names.sort();
    if names.is_empty() {
        return Err(format!("no *{suffix} in catalog/{locale}"));
    }

    let mut entries: BTreeMap<String, String> = BTreeMap::new();
    for name in &names {
        let Some(bundle) = name.strip_suffix(&suffix) else {
            return Err(format!("bad file name {name}"));
        };
        let bundle = bundle.to_owned();
        // Java .properties are ISO-8859-1 with \uXXXX escapes; the vendored
        // files are pure ASCII, so latin-1 byte mapping is exact.
        let raw = fs::read(dir.join(name)).map_err(|error| format!("read {name}: {error}"))?;
        let text: String = raw.iter().map(|&byte| byte as char).collect();
        for (key, value) in parse_properties(&text) {
            let fqn = format!("{bundle}.{key}");
            if entries.insert(fqn.clone(), value).is_some() {
                return Err(format!("duplicate key {fqn} in catalog/{locale}/{name}"));
            }
        }
    }
    Ok((names.len(), entries))
}

/// `//` line-comment item for genco's Rust language.
///
/// The stock Rust lang ships no comment items (unlike genco's C#
/// `Comment` / Dart `DocComment`), and `//` text inside `quote!` is
/// discarded by the macro lexer while `///` becomes `#[doc]`. These
/// items fill the gap via the open `FormatInto` trait, mirroring
/// genco's own comment implementations.
struct LineComment(Vec<String>);

impl genco::tokens::FormatInto<Rust> for LineComment {
    fn format_into(self, tokens: &mut rust::Tokens) {
        for line in &self.0 {
            tokens.push();
            tokens.append(genco::tokens::static_literal("//"));
            tokens.space();
            tokens.append(line.as_str());
        }
    }
}

/// `///` doc-comment item; see [`LineComment`].
struct DocComment(Vec<String>);

impl genco::tokens::FormatInto<Rust> for DocComment {
    fn format_into(self, tokens: &mut rust::Tokens) {
        for line in &self.0 {
            tokens.push();
            tokens.append(genco::tokens::static_literal("///"));
            tokens.space();
            tokens.append(line.as_str());
        }
    }
}

/// Write (when changed) `src/catalog_<locale>.generated.rs`.
///
/// The Rust source is emitted with genco's built-in Rust language
/// (`genco::rust`): identifiers, numbers and string literals are
/// interpolated quoted tokens, and genco's whitespace-aware renderer
/// reproduces the established file layout (4-space indent, one table
/// entry per line, method chain breaks preserved from the quote).
fn emit_locale(
    manifest: &Path,
    locale: &str,
    bundles_entries: &(usize, BTreeMap<String, String>),
) -> Result<(), String> {
    use genco::prelude::*;

    let (bundles, entries) = bundles_entries;
    let bundles = *bundles;
    let fn_name = format!("lookup_{}_generated", locale.to_lowercase());
    let table_name = format!("LOOKUP_{}_TABLE", locale.to_uppercase());
    // `en` keeps its historic constant names; other locales get prefixed ones.
    let (count_const, bundle_const) = if locale == "en" {
        ("EN_ENTRY_COUNT".to_owned(), "EN_BUNDLE_COUNT".to_owned())
    } else {
        (
            format!("{}_ENTRY_COUNT", locale.to_uppercase()),
            format!("{}_BUNDLE_COUNT", locale.to_uppercase()),
        )
    };
    let entry_count = entries.len();
    let pairs: Vec<(&str, &str)> = entries
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    // Borrowed shadows: genco interpolation would otherwise move the
    // Strings (table_name is interpolated twice).
    let count_const = &count_const;
    let bundle_const = &bundle_const;
    let fn_name = &fn_name;
    let table_name = &table_name;

    // One token stream: comment items and quote! segments appended in
    // file order; tokens.push() inserts the blank-line separators.
    let consts: rust::Tokens = quote! {
        pub const $count_const: usize = $entry_count;
        pub const $bundle_const: usize = $bundles;
    };
    let table: rust::Tokens = quote! {
        pub const $table_name: &[(&str, &str)] = &[$(ref toks {
            toks.indent();
            for (index, (key, value)) in pairs.iter().enumerate() {
                if index != 0 {
                    toks.push();
                }
                let entry: rust::Tokens = quote! { ($(quoted(*key)), $(quoted(*value))), };
                toks.append(entry);
            }
            toks.unindent();
        })];
    };
    let lookup: rust::Tokens = quote! {
        #[must_use]
        pub fn $fn_name(key: &str) -> Option<&'static str> {
            $table_name
                .binary_search_by_key(&key, |(known, _)| known)
                .ok()
                .map(|index| $table_name[index].1)
        }
    };

    let mut tokens = rust::Tokens::new();
    tokens.append(LineComment(vec![
        "DO NOT EDIT — generated by crates/flex-localization/build.rs".to_owned(),
        format!("from catalog/{locale}/*_{locale}.properties. Source of truth is the"),
        ".properties files; this file is rewritten on every build.".to_owned(),
        format!("Bundles: {bundles}, entries: {entry_count}."),
    ]));
    tokens.push();
    tokens.push();
    tokens.append(consts);
    tokens.push();
    tokens.push();
    tokens.append(DocComment(vec![
        "Sorted `(<bundle>.<key>, template)` table for the lookup below.".to_owned(),
    ]));
    tokens.push();
    tokens.append(table);
    tokens.push();
    tokens.push();
    tokens.append(DocComment(vec![
        format!("`{locale}` template for a fully-qualified `<bundle>.<key>`."),
        "`None` for unknown keys (caller falls back toward `en`, mirroring".to_owned(),
        "`LocalizationManager`'s language → `en` chain).".to_owned(),
    ]));
    tokens.push();
    tokens.append(lookup);

    let rendered = tokens
        .to_string()
        .map_err(|error| format!("genco render {locale}: {error}"))?;
    let mut out = rendered.trim_start_matches('\n').to_owned();
    if !out.ends_with('\n') {
        out.push('\n');
    }

    let dest = manifest
        .join("src")
        .join(format!("catalog_{locale}.generated.rs"));
    let old = fs::read_to_string(&dest).unwrap_or_default();
    if old != out {
        fs::write(&dest, &out)
            .map_err(|error| format!("cannot write {}: {error}", dest.display()))?;
    }
    Ok(())
}

/// Minimal Java `.properties` parser: `#`/`!` comments, `\` line
/// continuations, first unescaped `=`/`:`/whitespace separator, and the
/// standard backslash escapes including `\uXXXX`.
fn parse_properties(text: &str) -> Vec<(String, String)> {
    // 1. Join continuation lines (trailing unescaped `\`).
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut continued = false;
    // Normalize CRLF first.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for raw in text.split('\n') {
        let line = if continued {
            // Leading whitespace on continuation lines is discarded.
            raw.trim_start().to_owned()
        } else {
            raw.to_owned()
        };
        continued = false;
        // Count trailing backslashes: odd => continuation.
        let backslashes = line.bytes().rev().take_while(|&byte| byte == b'\\').count();
        if backslashes % 2 == 1 {
            current.push_str(&line[..line.len() - 1]);
            continued = true;
        } else {
            current.push_str(&line);
            lines.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }

    // 2. Split into key/value pairs.
    let mut out = Vec::new();
    for line in lines {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
            continue;
        }
        let bytes = line.as_bytes();
        let mut sep: Option<usize> = None;
        let mut index = 0;
        while index < bytes.len() {
            let byte = bytes[index];
            if byte == b'\\' {
                index += 2;
                continue;
            }
            if byte == b'=' || byte == b':' {
                sep = Some(index);
                break;
            }
            if byte == b' ' || byte == b'\t' || byte == 0x0c {
                sep = Some(index);
                break;
            }
            index += 1;
        }
        let (raw_key, raw_val) = match sep {
            Some(position) => {
                // Skip separator run (`=`/`:` plus surrounding whitespace).
                let mut end = position;
                while end < bytes.len()
                    && (bytes[end] == b' ' || bytes[end] == b'\t' || bytes[end] == 0x0c)
                {
                    end += 1;
                }
                if end < bytes.len() && (bytes[end] == b'=' || bytes[end] == b':') {
                    end += 1;
                    while end < bytes.len()
                        && (bytes[end] == b' ' || bytes[end] == b'\t' || bytes[end] == 0x0c)
                    {
                        end += 1;
                    }
                }
                (
                    line[..position].to_owned(),
                    line[end.min(line.len())..].to_owned(),
                )
            }
            None => (line.clone(), String::new()),
        };
        out.push((unescape(raw_key.trim_end()), unescape(&raw_val)));
    }
    out
}

/// Resolve Java `.properties` backslash escapes.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(char_) = chars.next() {
        if char_ != '\\' {
            out.push(char_);
            continue;
        }
        match chars.next() {
            None => out.push('\\'),
            Some('u') => {
                let mut hex = String::new();
                // `\u` may be followed by multiple `u`s; then 4 hex digits.
                while chars.peek() == Some(&'u') {
                    chars.next();
                }
                for _ in 0..4 {
                    match chars.next() {
                        Some(hex_digit) => hex.push(hex_digit),
                        None => break,
                    }
                }
                if let Some(decoded) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(decoded);
                } else {
                    out.push('\\');
                    out.push('u');
                    out.push_str(&hex);
                }
            }
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\x0C'),
            Some(other) => out.push(other), // `\\`, `\ `, `\=`, `\:`, `\$`, ...
        }
    }
    out
}
