//! Constructor emission split from `trailing` for the layout cap.

use super::super::super::genco_render::indented;
use super::super::super::{Codegen, Emitter};
use super::super::INDENT;

impl Codegen<'_> {
    /// Constructor: `super()`, `_document` wiring, binding setup call,
    /// the `// properties` section (root props, content, declaration
    /// calls, states), the `// events` section, and the initial
    /// `Binding.execute()` loop.
    pub(crate) fn emit_constructor(&mut self, e: &mut Emitter, class_name: &str, visual: bool) {
        e.push_tokens(super::super::super::genco_render::doc_block(&[
            "    /**",
            "     * @private",
            "     **/",
        ]));
        e.push_signature_tokens(indented(
            "    ",
            super::super::super::genco_render::signature_tokens("public", class_name, &[], None),
        ));
        e.push_tokens(super::super::super::genco_render::open_brace("    "));
        e.push_tokens(super::super::super::genco_render::indented(
            "        ",
            genco::quote!(super();),
        ));
        e.push_blank();
        if visual && !self.opts.renderer {
            // `ClassDef.vm`: the document must be set before `initialize()`
            // because children can access their parent's document in
            // `executeBindings()`.
            e.push_tokens(super::super::super::genco_render::indented(
                "        ",
                genco::quote!(mx_internal::_document = this;),
            ));
            e.push_blank();
            e.push_blank();
        }
        if !self.bindings.is_empty() {
            self.emit_binding_initializers(e);
        } else if visual {
            e.push_blank();
            e.push_blank();
        }
        e.push_tokens(super::super::super::genco_render::indented(
            "        ",
            genco_lang_as3::CommentItem::tokens("layer initializers"),
        ));
        for (line, mxml_line) in &self.layers.init_lines {
            // Layer initializer calls flush the DesignLayer
            // element's line (bin-SDK ABC probe, ctor first flush).
            let mxml_line = usize::try_from(*mxml_line).unwrap_or(0);
            e.embed_tokens(indented("        ", line.clone()), mxml_line);
        }
        e.push_blank();
        e.push_tokens(super::super::super::genco_render::raw("       "));
        e.push_tokens(super::super::super::genco_render::indented(
            "        ",
            genco_lang_as3::CommentItem::tokens("properties"),
        ));
        for line in &self.body {
            e.push_tokens(indented(INDENT, line.clone()));
        }
        // Declaration calls (`MxmlDocument.declarations` TreeMap
        // order): each maps to its declaring element's line
        // (ctor DebugLine for `fx:Array items` is the Array line).
        for (id, call) in &self.decl_calls {
            let mxml_line = self
                .members
                .get(id)
                .map_or(0, |member| usize::try_from(member.line).unwrap_or(0));
            e.embed_tokens(indented(INDENT, call.clone()), mxml_line);
        }
        e.push_blank();
        e.push_blank();
        e.push_tokens(super::super::super::genco_render::indented(
            "        ",
            genco_lang_as3::CommentItem::tokens("events"),
        ));
        for line in &self.root_events {
            e.push_tokens(indented(INDENT, line.clone()));
        }
        for line in &self.states_lines {
            e.push_tokens(indented(INDENT, line.clone()));
        }
        if !self.bindings.is_empty() {
            for _ in 0..10 {
                e.push_blank();
            }
            e.push_tokens(super::super::super::genco_render::indented(
                "        ",
                genco::quote!(for (var i:uint = 0; i < bindings.length; i++)),
            ));
            e.push_tokens(super::super::super::genco_render::open_brace("        "));
            e.push_tokens(super::super::super::genco_render::indented(
                "            ",
                genco::quote!(Binding(bindings[i]).execute();),
            ));
            e.push_tokens(super::super::super::genco_render::close_brace("        "));
            e.push_blank();
            e.push_blank();
        } else if self.is_2006 {
            // Version-gated states declaration: `MxmlDocument.
            // getStatesDeclaration` (`MxmlDocument.java:1023-1027`)
            // returns an empty fragment list below version 4, so a
            // 2006 document's constructor closes with only the
            // `emitInitialBindingExecutions` macro blanks (4). At
            // version >= 4, `StatesGenerator.
            // getStatesInitializerFragments` (`StatesGenerator.java:
            // 75-90`) additionally emits four `"\n"` separator
            // fragments (8 blank lines through the `ClassDef.vm`
            // foreach), for 12 total. Verified against `mxmlc -keep`
            // output for `mx:Application`/`mx:VBox` (2006, 4 blanks)
            // vs `s:Application`/`s:Group` (2009, 12 blanks).
            for _ in 0..4 {
                e.push_blank();
            }
        } else {
            for _ in 0..12 {
                e.push_blank();
            }
        }
        e.push_tokens(super::super::super::genco_render::close_brace("    "));
    }
}
