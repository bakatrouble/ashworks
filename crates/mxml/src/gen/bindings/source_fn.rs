//! Attribute-binding source functions (`generateSourceFunction`):
//! destination-type-directed bodies for `emitBindingsSetup`.

use genco::quote;

use super::super::genco_render::{indented, quoted};
use super::super::{Codegen, Emitter};

impl Codegen<'_> {
    /// Source function for one attribute binding
    /// (`generateSourceFunction`, `ImplementationGenerator.java:2481-2531`):
    /// a `String` destination converts through `String(result)`, an
    /// `Array` destination wraps a non-array/non-`Proxy` result in a
    /// one-element array (`generateSourceFunctionArrayConversion`,
    /// `ImplementationGenerator.java:2510-2512,2533-2591`;
    /// `ClassDefLib.vm:489-491`), anything else returns the source.
    pub(crate) fn emit_binding_source_fn(
        e: &mut Emitter,
        dest_ty: &str,
        source: &genco_lang_as3::Tokens,
        line: u32,
    ) {
        let mxml_line = usize::try_from(line).unwrap_or(0);
        e.push_tokens(indented("            ", quote!(function():$dest_ty)));
        e.push_tokens(super::super::genco_render::open_brace("            "));
        if dest_ty == "String" {
            e.embed_tokens_compile_only(
                indented("                ", quote!(var result:* = ($source);)),
                mxml_line,
            );
            e.push_tokens(super::super::genco_render::indented(
                "                ",
                genco::quote!(return (result == undefined ? null : String(result));),
            ));
        } else if dest_ty == "Array" {
            e.embed_tokens_compile_only(
                indented("                ", quote!(var result:* = ($source);)),
                mxml_line,
            );
            e.push_tokens(indented(
                "                ",
                quote!(return ((result == null) || (result is Array) || (result is flash.utils.Proxy) ? result : [result]);),
            ));
        } else {
            e.push_blank();
            e.embed_tokens_compile_only(
                indented("                ", quote!(return ($source);)),
                mxml_line,
            );
        }
    }

    /// Closing argument(s) after the destination path: Java appends
    /// the source property name for a public-property source even
    /// when the `Array` destination forced the source-function form
    /// (`ImplementationGenerator.java:614-618`). The
    /// `ClassDefLib.vm:517-521` twin omits it for `Array`, but the
    /// default compile takes the AST path
    /// (`CompilerConfiguration.java:3132,1067-1071`).
    pub(crate) fn emit_binding_close(
        e: &mut Emitter,
        public: bool,
        source: &genco_lang_as3::Tokens,
    ) {
        if public {
            let source_text = super::super::genco_render::render_line(source);
            let name = source_text
                .trim()
                .trim_start_matches('(')
                .trim_end_matches(')');
            let mut close = quote!(, $(quoted(name)));
            close.append(");");
            e.push_tokens(indented("            ", close));
        } else {
            e.push_tokens(super::super::genco_render::punct_line("            ", ");"));
        }
    }
}
