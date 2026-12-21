//! Attribute-binding source functions (`generateSourceFunction`):
//! destination-type-directed bodies for `emitBindingsSetup`.

use super::super::render::{indented, quoted};
use super::super::{Codegen, Emitter};

impl Codegen<'_> {
    /// Source function for one attribute binding
    /// (`generateSourceFunction`, `ImplementationGenerator.java:2481-2531`):
    /// a `String` destination converts through `String(result)`, an
    /// `Array` destination wraps a non-array/non-`Proxy` result in a
    /// one-element array (`generateSourceFunctionArrayConversion`,
    /// `ImplementationGenerator.java:2510-2512,2533-2591`;
    /// `ClassDefLib.vm:489-491`), anything else returns the source.
    pub(crate) fn emit_binding_source_fn(e: &mut Emitter, dest_ty: &str, source: &str, line: u32) {
        let mxml_line = usize::try_from(line).unwrap_or(0);
        e.push_line(&indented("            ", format!("function():{dest_ty}")));
        e.push_line(&super::super::render::open_brace("            "));
        if dest_ty == "String" {
            e.embed_line_compile_only(
                &indented("                ", format!("var result:* = ({source});")),
                mxml_line,
            );
            e.push_line(&super::super::render::indented(
                "                ",
                "return (result == undefined ? null : String(result));",
            ));
        } else if dest_ty == "Array" {
            e.embed_line_compile_only(
                &indented("                ", format!("var result:* = ({source});")),
                mxml_line,
            );
            e.push_line(&indented(
                "                ",
                "return ((result == null) || (result is Array) || (result is flash.utils.Proxy) ? result : [result]);",
            ));
        } else {
            e.push_blank();
            e.embed_line_compile_only(
                &indented("                ", format!("return ({source});")),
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
    pub(crate) fn emit_binding_close(e: &mut Emitter, public: bool, source: &str) {
        if public {
            let name = source.trim().trim_start_matches('(').trim_end_matches(')');
            let close = format!(", {});", quoted(name));
            e.push_line(&indented("            ", &close));
        } else {
            e.push_line(&super::super::render::punct_line("            ", ");"));
        }
    }
}
