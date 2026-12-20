//! `emit_bindings_setup` tail (attribute two-way reverse entries
//! and counterpart linking) plus the reverse-entry emitter
//! (split from `mod.rs` for the 400-line cap, comments kept
//! with their code).

use genco::quote;

use super::super::genco_render::{indented, quoted};
use super::super::{Codegen, Emitter};

impl Codegen<'_> {
    /// Tail of `emit_bindings_setup`: attribute two-way reverse
    /// entries, then counterpart/primary linking, then close.
    pub(super) fn emit_setup_tail(
        e: &mut Emitter,
        mut idx: usize,
        pairs: &[(usize, usize)],
        attr_pending: &[(usize, genco_lang_as3::Tokens, genco_lang_as3::Tokens, u32)],
    ) {
        let mut attr_pairs: Vec<(usize, usize)> = Vec::new();
        for (fwd, source, dest, line) in attr_pending {
            Self::emit_attr_reverse_entry(e, idx, source, dest, *line);
            attr_pairs.push((*fwd, idx));
            idx += 1;
        }
        for (fwd, rev) in pairs {
            let (fwd, rev) = (*fwd, *rev);
            e.push_tokens(indented(
                "        ",
                quote!(result[$rev].twoWayCounterpart = result[$fwd];),
            ));
            e.push_tokens(indented(
                "        ",
                quote!(result[$fwd].twoWayCounterpart = result[$rev];),
            ));
        }
        for (fwd, rev) in &attr_pairs {
            let (fwd, rev) = (*fwd, *rev);
            e.push_tokens(indented(
                "        ",
                quote!(result[$rev].twoWayCounterpart = result[$fwd];),
            ));
            e.push_blank();
            e.push_tokens(indented(
                "        ",
                quote!(result[$fwd].isTwoWayPrimary = true;),
            ));
            e.push_tokens(indented(
                "        ",
                quote!(result[$fwd].twoWayCounterpart = result[$rev];),
            ));
        }
        e.push_blank();
        e.push_tokens(super::super::genco_render::indented(
            "        ",
            genco::quote!(return result;),
        ));
        e.push_tokens(super::super::genco_render::close_brace("    "));
    }

    /// One attribute two-way reverse entry (appended after every
    /// forward entry): untyped source function over the destination,
    /// destination setter closure assigning the original source.
    pub(super) fn emit_attr_reverse_entry(
        e: &mut Emitter,
        idx: usize,
        source: &genco_lang_as3::Tokens,
        dest: &genco_lang_as3::Tokens,
        line: u32,
    ) {
        e.push_tokens(super::super::genco_render::binding_head(
            "        ",
            "mx.binding.Binding",
            idx,
        ));
        e.push_tokens(super::super::genco_render::indented(
            "            ",
            genco::quote!(function():*),
        ));
        e.push_tokens(super::super::genco_render::open_brace("            "));
        e.push_blank();
        e.push_tokens(indented("                ", quote!(return $dest;)));
        e.push_tokens(super::super::genco_render::punct_line("            ", "},"));
        e.push_tokens(super::super::genco_render::indented(
            "            ",
            genco::quote!(function(_sourceFunctionReturnValue:*):void),
        ));
        e.push_tokens(super::super::genco_render::open_brace("            "));
        e.push_blank();
        // Compile-only line map (`DualModeLineNumberMap`): the
        // reference anchors this generated store at the owning
        // element's MXML line (`AbstractSyntaxTreeLogAdapter.java:
        // 88-119`), which is where ASC reports a read-only source.
        e.embed_tokens_compile_only(
            indented(
                "                ",
                quote!($source = _sourceFunctionReturnValue;),
            ),
            usize::try_from(line).unwrap_or(0),
        );
        e.push_tokens(super::super::genco_render::punct_line("            ", "},"));
        let source_text = super::super::genco_render::render_line(source);
        e.push_tokens(indented("            ", quote!($(quoted(&source_text)))));
        e.push_tokens(super::super::genco_render::punct_line("            ", ");"));
        e.push_blank();
    }
}
