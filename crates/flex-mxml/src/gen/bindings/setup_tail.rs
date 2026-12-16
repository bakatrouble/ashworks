//! `emit_bindings_setup` tail (attribute two-way reverse entries
//! and counterpart linking) plus the reverse-entry emitter
//! (split from `mod.rs` for the 400-line cap, comments kept
//! with their code).

use super::super::{Codegen, Emitter};

impl Codegen<'_> {
    /// Tail of `emit_bindings_setup`: attribute two-way reverse
    /// entries, then counterpart/primary linking, then close.
    pub(super) fn emit_setup_tail(
        e: &mut Emitter,
        mut idx: usize,
        pairs: &[(usize, usize)],
        attr_pending: &[(usize, String, String, u32)],
    ) {
        let mut attr_pairs: Vec<(usize, usize)> = Vec::new();
        for (fwd, source, dest, line) in attr_pending {
            Self::emit_attr_reverse_entry(e, idx, source, dest, *line);
            attr_pairs.push((*fwd, idx));
            idx += 1;
        }
        for (fwd, rev) in pairs {
            e.push_line(&format!(
                "        result[{rev}].twoWayCounterpart = result[{fwd}];"
            ));
            e.push_line(&format!(
                "        result[{fwd}].twoWayCounterpart = result[{rev}];"
            ));
        }
        for (fwd, rev) in &attr_pairs {
            e.push_line(&format!(
                "        result[{rev}].twoWayCounterpart = result[{fwd}];"
            ));
            e.push_blank();
            e.push_line(&format!("        result[{fwd}].isTwoWayPrimary = true;"));
            e.push_line(&format!(
                "        result[{fwd}].twoWayCounterpart = result[{rev}];"
            ));
        }
        e.push_blank();
        e.push_line("        return result;");
        e.push_line("    }");
    }

    /// One attribute two-way reverse entry (appended after every
    /// forward entry): untyped source function over the destination,
    /// destination setter closure assigning the original source.
    pub(super) fn emit_attr_reverse_entry(
        e: &mut Emitter,
        idx: usize,
        source: &str,
        dest: &str,
        line: u32,
    ) {
        e.push_line(&format!(
            "        result[{idx}] = new mx.binding.Binding(this,"
        ));
        e.push_line("            function():*");
        e.push_line("            {");
        e.push_blank();
        e.push_line(&format!("                return {dest};"));
        e.push_line("            },");
        e.push_line("            function(_sourceFunctionReturnValue:*):void");
        e.push_line("            {");
        e.push_blank();
        // Compile-only line map (`DualModeLineNumberMap`): the
        // reference anchors this generated store at the owning
        // element's MXML line (`AbstractSyntaxTreeLogAdapter.java:
        // 88-119`), which is where ASC reports a read-only source.
        e.embed_text_compile_only(
            &format!("                {source} = _sourceFunctionReturnValue;"),
            usize::try_from(line).unwrap_or(0),
        );
        e.push_line("            },");
        e.push_line(&format!("            \"{source}\""));
        e.push_line("            );");
        e.push_blank();
    }
}
