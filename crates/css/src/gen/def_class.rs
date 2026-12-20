//! `StyleDef.vm` port: per-subject mix-in class.

use genco::quote;

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_embeds, collect_embeds_from_sheet, collect_imports, font_face_embeds};
use super::emit::{
    EmitOutput, Emitter, comment, emit_at_embeds, emit_selector_ancestor, ind, quoted,
};
use super::ir::{AdvancedDeclIr, StyleDefIr, source_ordered_props};

/// Port of `StyleDef.vm`: `public class {class_name}` with
/// `init(fbs:IFlexModuleFactory)`. Flex 4 (`advanced`) emits one
/// `CSSStyleDeclaration` per selector with `defaultFactory` closures and
/// optional merged-style comparison; Flex 3 emits one merged declaration per
/// subject.
#[must_use]
pub fn emit_style_def_class(
    class_name: &str,
    sheet: &StyleSheet,
    opts: &CodegenOptions,
) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);
    // Resolved embeds render as var names in props, so collect from the
    // sheet values; unresolved embeds (none resolved) fall back to the
    // defs scan.
    let mut embeds = collect_embeds_from_sheet(sheet, None);
    if embeds.is_empty() {
        embeds = collect_embeds(&defs, None);
    }
    // Embed vars are declared in first-seen order (collection order,
    // with font-face embeds appended in first-seen order); each var
    // is initialized independently, so declaration order fixes only
    // trait slots, not behavior.
    embeds.extend(font_face_embeds(sheet));

    let mut em = Emitter::new();
    // StyleDef.vm starts with a CRLF + license comment block, which
    // renders as two leading blank lines before `package`.
    em.blank();
    em.blank();
    em.raw_line("package ");
    em.raw_line("{");
    em.blank();
    em.raw_line("import mx.core.IFlexModuleFactory;");
    if opts.advanced {
        em.raw_line("import mx.core.mx_internal;");
        em.raw_line("import mx.styles.CSSCondition;");
        em.raw_line("import mx.styles.CSSSelector;");
    }
    em.raw_line("import mx.styles.CSSStyleDeclaration;");
    em.raw_line("import mx.styles.IStyleManager2;");
    if !opts.allow_duplicate_default_style_declarations {
        em.raw_line("import mx.utils.ObjectUtil;");
    }
    for import in &imports {
        em.line(genco_lang_as3::ImportDirectiveItem::tokens(&import.path));
    }
    em.raw_line("[ExcludeClass]");
    em.blank();
    em.line(quote!(public class $class_name));
    em.raw_line("{");
    emit_at_embeds(&mut em, &embeds);
    em.raw_line("    public static function init(fbs:IFlexModuleFactory):void");
    em.raw_line("    {");
    em.raw_line("        var styleManager:IStyleManager2 = fbs.getImplementation(\"mx.styles::IStyleManager2\") as IStyleManager2;");
    em.blank();
    let allow_dup = opts.allow_duplicate_default_style_declarations;
    if opts.advanced {
        emit_style_def_advanced_body(&mut em, &defs, allow_dup);
    } else {
        emit_style_def_legacy_body(&mut em, &defs, allow_dup);
    }
    em.raw_line("    }");
    em.raw_line("}");
    em.blank();
    em.raw_line("}");
    em.finish()
}

fn emit_style_def_advanced_body(em: &mut Emitter, defs: &[StyleDefIr], allow_dup: bool) {
    let mut first = true;
    for def in defs {
        for decl in &def.declarations {
            if first {
                em.raw_line("        var conditions:Array = null;");
                em.raw_line("        var condition:CSSCondition = null;");
                em.raw_line("        var selector:CSSSelector = null;");
                em.raw_line("        var style:CSSStyleDeclaration;");
                em.raw_line("        var effects:Array;");
                em.blank();
                if !allow_dup {
                    em.raw_line("        var mergedStyle:CSSStyleDeclaration;");
                    em.blank();
                }
                first = false;
            }
            emit_advanced_decl(em, decl, allow_dup);
        }
    }
}

/// One Flex 4 style declaration: selector setup, guarded `defaultFactory`
/// closure, then the effects array and the merged-style comparison.
fn emit_advanced_decl(em: &mut Emitter, decl: &AdvancedDeclIr, allow_dup: bool) {
    em.raw_line("        //");
    em.line(comment("        ", &decl.selector_text));
    em.raw_line("        //");
    em.raw_line("        selector = null;");
    em.raw_line("        conditions = null;");
    emit_selector_ancestor(em, &decl.chain);
    if allow_dup {
        em.line(ind(
            "        ",
            quote!(style = styleManager.getStyleDeclaration($(quoted(&decl.selector_text)));),
        ));
        em.raw_line("        if (!style)");
        em.raw_line("        {");
        em.raw_line("            style = new CSSStyleDeclaration(selector, styleManager);");
        em.raw_line("        }");
    } else {
        em.line(ind(
            "        ",
            quote!(mergedStyle = styleManager.getMergedStyleDeclaration($(quoted(&decl.selector_text)));),
        ));
        em.raw_line(
            "        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);",
        );
    }
    em.blank();
    em.raw_line("        if (style.defaultFactory == null)");
    em.raw_line("        {");
    em.raw_line("            style.defaultFactory = function():void");
    em.raw_line("            {");
    for block in &decl.blocks {
        let guarded = block.media.is_some();
        if let Some(media) = &block.media {
            em.line(ind(
                "              ",
                quote!(if (styleManager.acceptMediaList($(quoted(media))))),
            ));
            em.raw_line("              {");
        }
        for prop in source_ordered_props(&block.props) {
            let name = &prop.name;
            let value = &prop.value;
            em.line(ind("                ", quote!(this.$name = $value;)));
        }
        if guarded {
            em.raw_line("              }");
        }
    }
    em.raw_line("            };");
    em.raw_line("        }");
    em.blank();
    if decl.has_effect_styles() {
        em.raw_line("        effects = style.mx_internal::effects;");
        em.raw_line("        if (!effects)");
        em.raw_line("        {");
        em.raw_line("            effects = style.mx_internal::effects = [];");
        em.raw_line("        }");
    }
    for block in &decl.blocks {
        if block.effects.is_empty() {
            continue;
        }
        if let Some(media) = &block.media {
            em.line(ind(
                "        ",
                quote!(if (styleManager.acceptMediaList($(quoted(media))))),
            ));
            em.raw_line("        {");
        }
        for effect in &block.effects {
            em.line(ind("          ", quote!(effects.push($(quoted(effect)));)));
        }
        if block.media.is_some() {
            em.raw_line("        }");
        }
    }
    if !allow_dup {
        em.raw_line("        if (mergedStyle != null && ");
        em.raw_line("            (mergedStyle.defaultFactory == null ||");
        em.raw_line("            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))");
        em.raw_line("        {");
        em.raw_line("            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);");
        em.raw_line("        }");
    }
    em.blank();
}

fn emit_style_def_legacy_body(em: &mut Emitter, defs: &[StyleDefIr], allow_dup: bool) {
    let mut first = true;
    for def in defs {
        if first {
            em.raw_line("    var style:CSSStyleDeclaration;");
            em.raw_line("    var effects:Array;");
            if !allow_dup {
                em.raw_line("    var mergedStyle:CSSStyleDeclaration;");
            }
            first = false;
        }
        let type_name = def.type_name();
        // `getStyleDeclaration` keys on `is_type_selector` alone; the
        // `setStyleDeclaration` calls also treat `global`/`*` subjects
        // as plain (template conditions preserved verbatim).
        let plain = def.is_type_selector || def.subject == "global" || def.subject == "*";
        let selector = if plain {
            type_name.clone()
        } else {
            format!(".{type_name}")
        };
        let dotted = format!(".{type_name}");
        if allow_dup {
            let get_selector = if def.is_type_selector {
                &type_name
            } else {
                &dotted
            };
            em.line(ind(
                "        ",
                quote!(style = styleManager.getStyleDeclaration($(quoted(get_selector)));),
            ));
            em.raw_line("        if (!style)");
            em.raw_line("        {");
            em.raw_line("            style = new CSSStyleDeclaration(null, styleManager);");
            em.line(ind(
                "            ",
                quote!(styleManager.setStyleDeclaration($(quoted(&selector)), style, false);),
            ));
            em.raw_line("        }");
            em.blank();
        } else {
            let get_selector = if def.is_type_selector {
                &type_name
            } else {
                &dotted
            };
            em.line(ind(
                "        ",
                quote!(mergedStyle = styleManager.getStyleDeclaration($(quoted(get_selector)));),
            ));
            em.blank();
            em.raw_line("        style = new CSSStyleDeclaration(null, styleManager);");
            em.blank();
        }
        em.raw_line("        if (style.defaultFactory == null)");
        em.raw_line("        {");
        em.raw_line("            style.defaultFactory = function():void");
        em.raw_line("            {");
        for prop in source_ordered_props(&def.styles) {
            let name = &prop.name;
            let value = &prop.value;
            em.line(ind("                ", quote!(this.$name = $value;)));
        }
        em.raw_line("            };");
        em.raw_line("        }");
        em.blank();
        if !def.effect_styles.is_empty() {
            em.raw_line("        effects = style.mx_internal::effects;");
            em.raw_line("        if (!effects)");
            em.raw_line("        {");
            em.raw_line("            effects = style.mx_internal::effects = [];");
            em.raw_line("        }");
            for effect in &def.effect_styles {
                em.line(ind("        ", quote!(effects.push($(quoted(effect)));)));
            }
        }
        if !allow_dup {
            em.raw_line(
                "        if (mergedStyle == null || !mergedStyle.mx_internal::equals(style))",
            );
        }
        em.line(ind(
            "            ",
            quote!(styleManager.setStyleDeclaration($(quoted(&selector)), style, false);),
        ));
        em.blank();
    }
}
