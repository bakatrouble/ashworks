//! `StyleLibrary.vm` and `FontFaceRules.vm` ports.

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_imports, font_face_embeds};
use super::emit::{EmitOutput, Emitter, emit_at_embeds};

/// Port of `StyleLibrary.vm`: package imports plus an `[ExcludeClass]` shell.
/// (The template's class body really is just the import list repeated as
/// statements — reproduced faithfully.)
#[must_use]
pub fn emit_style_library(sheet: &StyleSheet, opts: &CodegenOptions) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);

    let mut em = Emitter::new();
    em.line("package");
    em.line("{");
    for import in &imports {
        em.embed(&format!("import {};", import.path), import.line);
    }
    em.blank();
    em.line("[ExcludeClass]");
    em.line(&format!("public class {}", opts.module_name));
    em.line("{");
    for import in &imports {
        em.line(&format!("    {};", import.path));
    }
    em.blank();
    em.line("}");
    em.blank();
    em.line("}");
    em.finish()
}

/// Port of `FontFaceRules.vm`: `public class _FontFaceRules` with one
/// `[Embed(…)]` per `@font-face` rule and an empty `init`.
#[must_use]
pub fn emit_font_face_rules(sheet: &StyleSheet) -> EmitOutput {
    let embeds = font_face_embeds(sheet);
    let mut em = Emitter::new();
    em.line("package ");
    em.line("{");
    em.blank();
    em.line("import mx.core.IFlexModuleFactory;");
    em.blank();
    em.line("public class _FontFaceRules");
    em.line("{");
    emit_at_embeds(&mut em, &embeds);
    em.blank();
    em.line("    public static function init(fbs:IFlexModuleFactory):void");
    em.line("    {");
    em.line("    }");
    em.line("}");
    em.blank();
    em.line("}");
    em.finish()
}
