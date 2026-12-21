//! `emit_bindings_setup` tail (attribute two-way reverse entries
//! and counterpart linking) plus the reverse-entry emitter
//! (split from `mod.rs` for the 400-line cap, comments kept
//! with their code).

use super::super::render::{indented, quoted};
use super::super::{Codegen, Emitter};

impl Codegen<'_> {
    /// Tail of `emit_bindings_setup`: attribute two-way reverse
    /// entries, then counterpart/primary linking, then close.
    pub(super) fn emit_setup_tail(
        e: &mut Emitter,
        mut idx: usize,
        pairs: &[(usize, usize)],
        attr_pending: &[(usize, super::super::Frag, super::super::Frag, u32)],
    ) {
        let mut attr_pairs: Vec<(usize, usize)> = Vec::new();
        for (fwd, source, dest, line) in attr_pending {
            Self::emit_attr_reverse_entry(e, idx, source, dest, *line);
            attr_pairs.push((*fwd, idx));
            idx += 1;
        }
        for (fwd, rev) in pairs {
            let (fwd, rev) = (*fwd, *rev);
            e.push_line(&indented(
                "        ",
                format!("result[{rev}].twoWayCounterpart = result[{fwd}];"),
            ));
            e.push_line(&indented(
                "        ",
                format!("result[{fwd}].twoWayCounterpart = result[{rev}];"),
            ));
        }
        for (fwd, rev) in &attr_pairs {
            let (fwd, rev) = (*fwd, *rev);
            e.push_line(&indented(
                "        ",
                format!("result[{rev}].twoWayCounterpart = result[{fwd}];"),
            ));
            e.push_blank();
            e.push_line(&indented(
                "        ",
                format!("result[{fwd}].isTwoWayPrimary = true;"),
            ));
            e.push_line(&indented(
                "        ",
                format!("result[{fwd}].twoWayCounterpart = result[{rev}];"),
            ));
        }
        e.push_blank();
        e.push_line(&super::super::render::indented(
            "        ",
            "return result;",
        ));
        e.push_line(&super::super::render::close_brace("    "));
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
        e.push_line(&super::super::render::binding_head(
            "        ",
            "mx.binding.Binding",
            idx,
        ));
        e.push_line(&super::super::render::indented(
            "            ",
            "function():*",
        ));
        e.push_line(&super::super::render::open_brace("            "));
        e.push_blank();
        e.push_line(&indented("                ", format!("return {dest};")));
        e.push_line(&super::super::render::punct_line("            ", "},"));
        e.push_line(&super::super::render::indented(
            "            ",
            "function(_sourceFunctionReturnValue:*):void",
        ));
        e.push_line(&super::super::render::open_brace("            "));
        e.push_blank();
        // Compile-only line map (`DualModeLineNumberMap`): the
        // reference anchors this generated store at the owning
        // element's MXML line (`AbstractSyntaxTreeLogAdapter.java:
        // 88-119`), which is where ASC reports a read-only source.
        e.embed_line_compile_only(
            &indented(
                "                ",
                format!("{source} = _sourceFunctionReturnValue;"),
            ),
            usize::try_from(line).unwrap_or(0),
        );
        e.push_line(&super::super::render::punct_line("            ", "},"));
        e.push_line(&indented("            ", quoted(source)));
        e.push_line(&super::super::render::punct_line("            ", ");"));
        e.push_blank();
    }
}
