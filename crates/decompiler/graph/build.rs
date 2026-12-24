// SPDX-License-Identifier: LGPL-3.0-or-later
//! Generates `ALL_INSTRUCTION_SET` from the vendored
//! `definition_table.tsv` data (Java
//! `AVM2Code.allInstructionSet` + per-opcode `*Ins`
//! constructor data): one row per table index, `-`
//! for a null slot. See the `.tsv` header for the
//! column layout.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let tsv_path = manifest.join("src/avm2_instructions/generated/definition_table.tsv");
    let text = match std::fs::read_to_string(&tsv_path) {
        Ok(text) => text,
        Err(err) => panic!("read definition_table.tsv: {err}"),
    };

    let mut out =
        String::from("pub static ALL_INSTRUCTION_SET: &[Option<InstructionDefinition>] = &[\n");
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "-" {
            out.push_str("    None,\n");
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert_eq!(cols.len(), 10, "bad definition_table row: {line}");
        let (code, name, operands, can_throw, flags, pop, push, dyn_, exit_, iftype) = (
            cols[0], cols[1], cols[2], cols[3], cols[4], cols[5], cols[6], cols[7], cols[8],
            cols[9],
        );
        let operand_list: Vec<&str> = operands.split(';').filter(|s| !s.is_empty()).collect();
        let operands_code = if operand_list.is_empty() {
            "&[]".to_string()
        } else {
            format!("&[{}]", operand_list.join(", "))
        };
        let flag_list: Vec<String> = flags
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|f| format!("Avm2InstructionFlag::{f}"))
            .collect();
        let flags_code = if flag_list.is_empty() {
            "&[]".to_string()
        } else {
            format!("&[{}]", flag_list.join(", "))
        };
        let _ = writeln!(
            out,
            "    Some(InstructionDefinition {{\n        code: {code},\n        name: {name},\n        operands: {operands_code},\n        can_throw: {can_throw},\n        flags: {flags_code},\n        stack_pop: {pop},\n        stack_push: {push},\n        dynamic_stack: {dyn_},\n        is_exit_instruction: {exit_},\n        if_type: {iftype},\n    }}),"
        );
    }
    out.push_str("];\n");

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    if let Err(err) = std::fs::write(out_dir.join("definition_table_gen.rs"), out) {
        panic!("write definition table: {err}");
    }
    println!("cargo:rerun-if-changed={}", tsv_path.display());
}
