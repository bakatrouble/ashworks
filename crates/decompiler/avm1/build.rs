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
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let txt_path = manifest.join("src/action/as2/generated/as2_classes.txt");
    let text = std::fs::read_to_string(&txt_path).expect("read as2_classes.txt");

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
        classes
            .get_mut(&cur)
            .expect("trait before class")
            .insert(name.to_string(), (is_method, is_static, typ.to_string()));
    }

    let mut out = String::new();
    out.push_str("pub const CLASS_TRAITS: &[(&str, &[TraitData])] = &[\n");
    for cls in &order {
        out.push_str(&format!("    (\n        \"{}\",\n        &[\n", esc(cls)));
        for (name, (is_method, is_static, typ)) in &classes[cls] {
            let (variant, field) = if *is_method {
                ("Method", "return_type")
            } else {
                ("Variable", "type_")
            };
            out.push_str(&format!(
                "            TraitData::{variant} {{\n                is_static: {is_static},\n                name: \"{}\",\n                {field}: \"{}\",\n            }},\n",
                esc(name),
                esc(typ)
            ));
        }
        out.push_str("        ],\n    ),\n");
    }
    out.push_str("];\n\npub const CLASS_INHERITANCE: &[(&str, &[&str])] = &[\n");
    for (cls, parents) in &inheritance {
        let list: Vec<String> = parents.iter().map(|p| format!("\"{}\"", esc(p))).collect();
        out.push_str(&format!(
            "    (\"{}\", &[{}]),\n",
            esc(cls),
            list.join(", ")
        ));
    }
    out.push_str("];\n");

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out_dir.join("classes_data_tables.rs"), out).expect("write tables");
    println!("cargo:rerun-if-changed={}", txt_path.display());
}
