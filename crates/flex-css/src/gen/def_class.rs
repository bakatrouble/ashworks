//! `StyleDef.vm` port: per-subject mix-in class.

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_embeds, collect_embeds_from_sheet, collect_imports, font_face_embeds};
use super::emit::{EmitOutput, Emitter, emit_at_embeds, emit_selector_ancestor};
use super::ir::{AdvancedDeclIr, EmbedIr, StyleDefIr, hashmap_ordered_props};

/// Reorder collected embeds into the reference `HashSet<AtEmbed>`
/// iteration order (`StyleDefList.getAtEmbeds()` creates a plain
/// `new HashSet<AtEmbed>()`, `StylesContainer.java:985-993`, and
/// `StyleDef.vm:45-48` declares one static var per entry in that
/// walk order, which fixes the `_Styles` class-trait/slot order).
/// `AtEmbed.hashCode()` is `propName.hashCode()`
/// (`AtEmbed.java:93-96`), so the walk is the JDK8 bucket order over
/// prop names at the default capacity (resizing only past the
/// 0.75 load factor over the emitted embeds themselves, insertion
/// = first-seen order), mirroring `collect_imports`. Font-face
/// embeds are appended afterwards in first-seen order (their
/// collection order is not yet probed).
fn bucket_order_embeds(embeds: &mut Vec<EmbedIr>) {
    let keys: Vec<String> = embeds.iter().map(|embed| embed.prop_name.clone()).collect();
    let order = crate::java_hash::hashmap_iteration_order(&keys);
    let old = std::mem::take(embeds);
    *embeds = order.into_iter().map(|index| old[index].clone()).collect();
}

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
    bucket_order_embeds(&mut embeds);
    embeds.extend(font_face_embeds(sheet));

    let mut em = Emitter::new();
    // StyleDef.vm starts with a CRLF + license comment block, which
    // renders as two leading blank lines before `package`.
    em.blank();
    em.blank();
    em.line("package ");
    em.line("{");
    em.blank();
    em.line("import mx.core.IFlexModuleFactory;");
    if opts.advanced {
        em.line("import mx.core.mx_internal;");
        em.line("import mx.styles.CSSCondition;");
        em.line("import mx.styles.CSSSelector;");
    }
    em.line("import mx.styles.CSSStyleDeclaration;");
    em.line("import mx.styles.IStyleManager2;");
    if !opts.allow_duplicate_default_style_declarations {
        em.line("import mx.utils.ObjectUtil;");
    }
    for import in &imports {
        em.line(&format!("import {};", import.path));
    }
    em.line("[ExcludeClass]");
    em.blank();
    em.line(&format!("public class {class_name}"));
    em.line("{");
    emit_at_embeds(&mut em, &embeds);
    em.line("    public static function init(fbs:IFlexModuleFactory):void");
    em.line("    {");
    em.line("        var styleManager:IStyleManager2 = fbs.getImplementation(\"mx.styles::IStyleManager2\") as IStyleManager2;");
    em.line("");
    let allow_dup = opts.allow_duplicate_default_style_declarations;
    if opts.advanced {
        emit_style_def_advanced_body(&mut em, &defs, allow_dup);
    } else {
        emit_style_def_legacy_body(&mut em, &defs, allow_dup);
    }
    em.line("    }");
    em.line("}");
    em.blank();
    em.line("}");
    em.finish()
}

fn emit_style_def_advanced_body(em: &mut Emitter, defs: &[StyleDefIr], allow_dup: bool) {
    let mut first = true;
    for def in defs {
        for decl in &def.declarations {
            if first {
                em.line("        var conditions:Array = null;");
                em.line("        var condition:CSSCondition = null;");
                em.line("        var selector:CSSSelector = null;");
                em.line("        var style:CSSStyleDeclaration;");
                em.line("        var effects:Array;");
                em.blank();
                if !allow_dup {
                    em.line("        var mergedStyle:CSSStyleDeclaration;");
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
    em.line("        //");
    em.line(&format!("        // {}", decl.selector_text));
    em.line("        //");
    em.line("        selector = null;");
    em.line("        conditions = null;");
    emit_selector_ancestor(em, &decl.chain);
    if allow_dup {
        em.line(&format!(
            "        style = styleManager.getStyleDeclaration(\"{}\");",
            decl.selector_text
        ));
        em.line("        if (!style)");
        em.line("        {");
        em.line("            style = new CSSStyleDeclaration(selector, styleManager);");
        em.line("        }");
    } else {
        em.line(&format!(
            "        mergedStyle = styleManager.getMergedStyleDeclaration(\"{}\");",
            decl.selector_text
        ));
        em.line(
            "        style = new CSSStyleDeclaration(selector, styleManager, mergedStyle == null);",
        );
    }
    em.blank();
    em.line("        if (style.defaultFactory == null)");
    em.line("        {");
    em.line("            style.defaultFactory = function():void");
    em.line("            {");
    for block in &decl.blocks {
        let guarded = block.media.is_some();
        if let Some(media) = &block.media {
            em.line(&format!(
                "              if (styleManager.acceptMediaList(\"{media}\"))"
            ));
            em.line("              {");
        }
        for prop in hashmap_ordered_props(&block.props) {
            em.line(&format!(
                "                this.{} = {};",
                prop.name, prop.value
            ));
        }
        if guarded {
            em.line("              }");
        }
    }
    em.line("            };");
    em.line("        }");
    em.blank();
    if decl.has_effect_styles() {
        em.line("        effects = style.mx_internal::effects;");
        em.line("        if (!effects)");
        em.line("        {");
        em.line("            effects = style.mx_internal::effects = [];");
        em.line("        }");
    }
    for block in &decl.blocks {
        if block.effects.is_empty() {
            continue;
        }
        if let Some(media) = &block.media {
            em.line(&format!(
                "        if (styleManager.acceptMediaList(\"{media}\"))"
            ));
            em.line("        {");
        }
        for effect in &block.effects {
            em.line(&format!("          effects.push(\"{effect}\");"));
        }
        if block.media.is_some() {
            em.line("        }");
        }
    }
    if !allow_dup {
        em.line("        if (mergedStyle != null && ");
        em.line("            (mergedStyle.defaultFactory == null ||");
        em.line("            ObjectUtil.compare(new style.defaultFactory(), new mergedStyle.defaultFactory())))");
        em.line("        {");
        em.line("            styleManager.setStyleDeclaration(style.mx_internal::selectorString, style, false);");
        em.line("        }");
    }
    em.blank();
}

fn emit_style_def_legacy_body(em: &mut Emitter, defs: &[StyleDefIr], allow_dup: bool) {
    let mut first = true;
    for def in defs {
        if first {
            em.line("    var style:CSSStyleDeclaration;");
            em.line("    var effects:Array;");
            if !allow_dup {
                em.line("    var mergedStyle:CSSStyleDeclaration;");
            }
            first = false;
        }
        let type_name = def.type_name();
        if allow_dup {
            if def.is_type_selector {
                em.line(&format!(
                    "        style = styleManager.getStyleDeclaration(\"{type_name}\");"
                ));
            } else {
                em.line(&format!(
                    "        style = styleManager.getStyleDeclaration(\".{type_name}\");"
                ));
            }
            em.line("        if (!style)");
            em.line("        {");
            em.line("            style = new CSSStyleDeclaration(null, styleManager);");
            if def.is_type_selector || def.subject == "global" || def.subject == "*" {
                em.line(&format!(
                    "            styleManager.setStyleDeclaration(\"{type_name}\", style, false);"
                ));
            } else {
                em.line(&format!(
                    "            styleManager.setStyleDeclaration(\".{type_name}\", style, false);"
                ));
            }
            em.line("        }");
            em.blank();
        } else {
            if def.is_type_selector {
                em.line(&format!(
                    "        mergedStyle = styleManager.getStyleDeclaration(\"{type_name}\");"
                ));
            } else {
                em.line(&format!(
                    "        mergedStyle = styleManager.getStyleDeclaration(\".{type_name}\");"
                ));
            }
            em.blank();
            em.line("        style = new CSSStyleDeclaration(null, styleManager);");
            em.blank();
        }
        em.line("        if (style.defaultFactory == null)");
        em.line("        {");
        em.line("            style.defaultFactory = function():void");
        em.line("            {");
        for prop in hashmap_ordered_props(&def.styles) {
            em.line(&format!(
                "                this.{} = {};",
                prop.name, prop.value
            ));
        }
        em.line("            };");
        em.line("        }");
        em.blank();
        if !def.effect_styles.is_empty() {
            em.line("        effects = style.mx_internal::effects;");
            em.line("        if (!effects)");
            em.line("        {");
            em.line("            effects = style.mx_internal::effects = [];");
            em.line("        }");
            for effect in &def.effect_styles {
                em.line(&format!("        effects.push(\"{effect}\");"));
            }
        }
        if !allow_dup {
            em.line("        if (mergedStyle == null || !mergedStyle.mx_internal::equals(style))");
        }
        if def.is_type_selector || def.subject == "global" || def.subject == "*" {
            em.line(&format!(
                "            styleManager.setStyleDeclaration(\"{type_name}\", style, false);"
            ));
        } else {
            em.line(&format!(
                "            styleManager.setStyleDeclaration(\".{type_name}\", style, false);"
            ));
        }
        em.blank();
    }
}
