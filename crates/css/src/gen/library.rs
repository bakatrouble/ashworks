//! `StyleLibrary.vm` and `FontFaceRules.vm` ports.

use genco::quote;

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_imports, font_face_embeds};
use super::emit::{EmitOutput, Emitter, emit_at_embeds, ind};

/// Port of `StyleLibrary.vm`: package imports plus an `[ExcludeClass]` shell.
/// (The template's class body really is just the import list repeated as
/// statements — reproduced faithfully.)
#[must_use]
pub fn emit_style_library(sheet: &StyleSheet, opts: &CodegenOptions) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);

    let mut em = Emitter::new();
    em.raw_line("package");
    em.raw_line("{");
    for import in &imports {
        em.embed(
            genco_lang_as3::ImportDirectiveItem::tokens(&import.path),
            import.line,
        );
    }
    em.blank();
    em.raw_line("[ExcludeClass]");
    let module_name = &opts.module_name;
    em.line(quote!(public class $module_name));
    em.raw_line("{");
    for import in &imports {
        let path = &import.path;
        em.line(ind("    ", quote!($path;)));
    }
    em.blank();
    em.raw_line("}");
    em.blank();
    em.raw_line("}");
    em.finish()
}

/// Port of `FontFaceRules.vm`: `public class _FontFaceRules` with one
/// `[Embed(…)]` per `@font-face` rule and an empty `init`.
#[must_use]
pub fn emit_font_face_rules(sheet: &StyleSheet) -> EmitOutput {
    let embeds = font_face_embeds(sheet);
    let mut em = Emitter::new();
    em.raw_line("package ");
    em.raw_line("{");
    em.blank();
    em.raw_line("import mx.core.IFlexModuleFactory;");
    em.blank();
    em.raw_line("public class _FontFaceRules");
    em.raw_line("{");
    emit_at_embeds(&mut em, &embeds);
    em.blank();
    em.raw_line("    public static function init(fbs:IFlexModuleFactory):void");
    em.raw_line("    {");
    em.raw_line("    }");
    em.raw_line("}");
    em.blank();
    em.raw_line("}");
    em.finish()
}
