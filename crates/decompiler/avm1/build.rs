// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generates the AS2 builtin class/trait tables
//! (`CLASS_TRAITS` / `CLASS_INHERITANCE`) from the
//! vendored `as2_classes.txt` resource (FFDec
//! `flash/action/as2/as2_classes.txt`), applying the
//! same rules as Java `ActionScript2Classes.initClasses`:
//! trim lines, split on single spaces, `class` /
//! `extends` / `static` markers; traits are stored
//! sorted by name (Java `TreeMap`), duplicates
//! overwritten by later entries; inheritance entries
//! are sorted by class name.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(c),
        }
    }
    out
}

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let txt_path = manifest.join("src/action/as2/generated/as2_classes.txt");
    let text = match std::fs::read_to_string(&txt_path) {
        Ok(text) => text,
        Err(err) => panic!("read as2_classes.txt: {err}"),
    };

    // (class order, traits by name, inheritance parents)
    let mut order: Vec<String> = Vec::new();
    let mut classes: BTreeMap<String, BTreeMap<String, (bool, bool, String)>> = BTreeMap::new();
    let mut inheritance: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut cur = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(' ').collect();
        if parts[0] == "class" {
            cur = parts[1].to_string();
            if !classes.contains_key(&cur) {
                order.push(cur.clone());
            }
            classes.insert(cur.clone(), BTreeMap::new());
            continue;
        }
        let mut is_static = false;
        let mut pos = 0;
        if parts[pos] == "static" {
            is_static = true;
            pos += 1;
        }
        if parts[pos] == "extends" {
            inheritance
                .entry(cur.clone())
                .or_default()
                .push(parts[pos + 1].to_string());
            continue;
        }
        let trait_type = parts[pos];
        let name = parts[pos + 1];
        let typ = parts[pos + 2];
        let is_method = match trait_type {
            "function" => true,
            "var" => false,
            other => panic!("unknown trait type: {other}"),
        };
        match classes.get_mut(&cur) {
            Some(traits) => {
                traits.insert(name.to_string(), (is_method, is_static, typ.to_string()));
            }
            None => panic!("trait before class: {cur}"),
        }
    }

    let mut out = String::from("pub const CLASS_TRAITS: &[(&str, &[TraitData])] = &[\n");
    for cls in &order {
        let _ = writeln!(out, "    (");
        let _ = writeln!(out, "        \"{}\",", esc(cls));
        out.push_str("        &[\n");
        for (name, (is_method, is_static, typ)) in &classes[cls] {
            let (variant, field) = if *is_method {
                ("Method", "return_type")
            } else {
                ("Variable", "type_")
            };
            let _ = writeln!(out, "            TraitData::{variant} {{");
            let _ = writeln!(out, "                is_static: {is_static},");
            let _ = writeln!(out, "                name: \"{}\",", esc(name));
            let _ = writeln!(out, "                {field}: \"{}\",", esc(typ));
            out.push_str("            },\n");
        }
        out.push_str("        ],\n    ),\n");
    }
    out.push_str("];\n\npub const CLASS_INHERITANCE: &[(&str, &[&str])] = &[\n");
    for (cls, parents) in &inheritance {
        let list: Vec<String> = parents.iter().map(|p| format!("\"{}\"", esc(p))).collect();
        let _ = writeln!(out, "    (\"{}\", &[{}]),", esc(cls), list.join(", "));
    }
    out.push_str("];\n");

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    if let Err(err) = std::fs::write(out_dir.join("classes_data_tables.rs"), out) {
        panic!("write AS2 class tables: {err}");
    }
    println!("cargo:rerun-if-changed={}", txt_path.display());
}
