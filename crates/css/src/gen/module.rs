//! `StyleModule.vm` port: runtime style module.

use genco::quote;

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_embeds, collect_imports, font_face_embeds_with_path};
use super::emit::{EmitOutput, Emitter, emit_at_embeds, emit_selector_ancestor, ind, quoted};
use super::ir::{StyleDefIr, source_ordered_props};

/// Port of `StyleModule.vm`: `public class {module} extends ModuleBase
/// implements IStyleModule` with `setStyleDeclarations` (advanced
/// `setLocalStyle` path or legacy merged path), `Font.registerFont` tail and
/// the fixed `unload*` scaffolding.
#[must_use]
pub fn emit_style_module(
    sheet: &StyleSheet,
    opts: &CodegenOptions,
    resolved_dir: Option<&str>,
) -> EmitOutput {
    let defs = build_style_defs(sheet, opts.advanced);
    let imports = collect_imports(&defs);
    let mut embeds = collect_embeds(&defs, resolved_dir);
    // Java: the `@font-face` `AtEmbed` mangled name hashes the embed
    // params incl. `_file` (the stylesheet path) — reconstruct it from
    // the resolved directory + `<module>.css`.
    let font_file_path = resolved_dir.map(|dir| format!("{dir}/{}.css", opts.module_name));
    let font_embeds = font_face_embeds_with_path(sheet, font_file_path.as_deref());
    embeds.extend(font_embeds.clone());

    let mut em = Emitter::new();
    em.raw_line("package");
    em.raw_line("{");
    em.raw_line("import flash.system.Security;");
    em.raw_line("import flash.text.Font;");
    em.raw_line("import mx.core.mx_internal;");
    em.raw_line("import mx.modules.ModuleBase;");
    if opts.advanced {
        em.raw_line("import mx.styles.CSSCondition;");
        em.raw_line("import mx.styles.CSSSelector;");
    }
    em.raw_line("import mx.styles.CSSStyleDeclaration;");
    em.raw_line("import mx.styles.StyleManager;");
    em.raw_line("import mx.styles.IStyleManager2;");
    em.raw_line("import mx.styles.IStyleModule;");
    em.blank();
    em.blank();
    for import in &imports {
        em.embed(
            genco_lang_as3::ImportDirectiveItem::tokens(&import.path),
            import.line,
        );
    }
    em.blank();
    em.raw_line("[ExcludeClass]");
    let module_name = &opts.module_name;
    em.line(quote!(public class $module_name extends ModuleBase implements IStyleModule));
    em.raw_line("{");
    emit_module_vars(&mut em);
    em.raw_line("    ");
    emit_at_embeds(&mut em, &embeds);
    em.blank();
    em.line(ind("    ", quote!(public function $module_name())));
    em.raw_line("    {");
    em.raw_line("        super();");
    em.raw_line("    }");
    em.raw_line("    ");
    em.raw_line("    public function setStyleDeclarations(styleManager:IStyleManager2):void");
    em.raw_line("    {");
    em.raw_line("        if (styleManager == null)");
    em.raw_line("            styleManager = StyleManager.getStyleManager(null);");
    em.blank();
    em.raw_line("        this.styleManager = styleManager;");
    em.raw_line("        ");
    if opts.advanced {
        em.raw_line("        var conditions:Array;");
        em.raw_line("        var condition:CSSCondition;");
        em.raw_line("        var selector:CSSSelector;");
    }
    em.raw_line("        var style:CSSStyleDeclaration;");
    em.raw_line("        var keys:Array;");
    em.raw_line("        var selectorString:String;");
    em.raw_line("        var effects:Array;");
    em.raw_line("        var addedEffects:Array;");
    em.blank();
    if opts.advanced {
        emit_style_module_advanced_body(&mut em, &defs);
    } else {
        emit_style_module_legacy_body(&mut em, &defs);
    }
    for embed in &font_embeds {
        let prop_name = &embed.prop_name;
        em.line(ind("        ", quote!(Font.registerFont($prop_name);)));
    }
    em.raw_line("    }");
    em.blank();
    emit_unload_scaffolding(&mut em);
    em.raw_line("}");
    em.blank();
    em.raw_line("}");
    em.finish()
}

/// The fixed private-var + `allowDomains` block of the module shell.
fn emit_module_vars(em: &mut Emitter) {
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private var selectors:Array = [];");
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private var overrideMap:Object = {};");
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private var effectMap:Object = {};");
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private var unloadGlobal:Boolean;");
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private var styleManager:IStyleManager2;");
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private static var domainsAllowed:Boolean = allowDomains();");
    em.blank();
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private static function allowDomains():Boolean");
    em.raw_line("    {");
    em.raw_line("        // allowDomain not allowed in AIR");
    em.raw_line("        if (Security.sandboxType != \"application\")");
    em.raw_line("            Security.allowDomain(\"*\");");
    em.raw_line("        return true;");
    em.raw_line("    }");
}

fn emit_style_module_advanced_body(em: &mut Emitter, defs: &[StyleDefIr]) {
    for def in defs {
        for decl in &def.declarations {
            em.raw_line("        selector = null;");
            em.raw_line("        conditions = null;");
            emit_selector_ancestor(em, &decl.chain);
            em.line(super::emit::comment("        ", &decl.selector_text));
            em.line(ind(
                "        ",
                quote!(selectorString = $(quoted(&decl.selector_text));),
            ));
            em.raw_line("        style = styleManager.getStyleDeclaration(selectorString);");
            em.raw_line("        if (!style)");
            em.raw_line("        {");
            em.raw_line("            style = new CSSStyleDeclaration(selector, styleManager);");
            em.raw_line("            selectors.push(selectorString);");
            em.raw_line("        }");
            em.blank();
            em.raw_line("        keys = overrideMap[selectorString];");
            em.blank();
            em.raw_line("        if (keys == null)");
            em.raw_line("        {");
            em.raw_line("            keys = [];");
            em.raw_line("            overrideMap[selectorString] = keys;");
            em.raw_line("        }");
            em.blank();
            for block in &decl.blocks {
                let guarded = block.media.is_some();
                if let Some(media) = &block.media {
                    em.line(ind(
                        "        ",
                        quote!(if (styleManager.acceptMediaList($(quoted(media))))),
                    ));
                    em.raw_line("        {");
                }
                for prop in source_ordered_props(&block.props) {
                    let name = quoted(&prop.name);
                    let value = &prop.value;
                    em.embed(
                        ind(
                            "        ",
                            quote!(style.mx_internal::setLocalStyle($(name), $value);),
                        ),
                        prop.line,
                    );
                    let prop_name = &prop.name;
                    em.line(ind("        ", quote!(keys.push($(quoted(prop_name)));)));
                }
                if guarded {
                    em.raw_line("        }");
                }
            }
            em.blank();
            if decl.has_effect_styles() {
                em.raw_line("        addedEffects = new Array();");
                em.raw_line("        effects = style.mx_internal::effects;");
                em.raw_line("        if (!effects)");
                em.raw_line("        {");
                em.raw_line("            effects = style.mx_internal::effects = [];");
                em.raw_line("        }");
                em.blank();
                for block in &decl.blocks {
                    if block.effects.is_empty() {
                        continue;
                    }
                    let guarded = block.media.is_some();
                    if let Some(media) = &block.media {
                        em.line(ind(
                            "        ",
                            quote!(if (styleManager.acceptMediaList($(quoted(media))))),
                        ));
                        em.raw_line("        {");
                    }
                    for effect in &block.effects {
                        em.line(ind("          ", quote!(effects.push($(quoted(effect)));)));
                        em.line(ind(
                            "          ",
                            quote!(addedEffects.push($(quoted(effect)));),
                        ));
                    }
                    if guarded {
                        em.raw_line("        }");
                    }
                }
                em.raw_line("        this.effectMap[selectorString] = addedEffects;");
            }
            em.blank();
        }
        if def.subject == "global" {
            em.blank();
            em.raw_line("        styleManager.stylesRoot = null;");
            em.raw_line("        styleManager.initProtoChainRoots();");
            em.raw_line("        unloadGlobal = true;");
            em.blank();
        }
    }
}

fn emit_style_module_legacy_body(em: &mut Emitter, defs: &[StyleDefIr]) {
    for def in defs {
        let type_name = def.type_name();
        if def.is_type_selector || def.subject == "global" || def.subject == "*" {
            em.line(ind(
                "        ",
                quote!(selectorString = $(quoted(&type_name));),
            ));
        } else {
            let dotted = format!(".{type_name}");
            em.line(ind(
                "        ",
                quote!(selectorString = $(quoted(&dotted));),
            ));
        }
        em.blank();
        em.raw_line("        style = styleManager.getStyleDeclaration(selectorString);");
        em.blank();
        em.raw_line("        if (!style)");
        em.raw_line("        {");
        em.raw_line("            style = new CSSStyleDeclaration(null, styleManager);");
        em.raw_line("            styleManager.setStyleDeclaration(selectorString, style, false);");
        em.raw_line("            selectors.push(selectorString);");
        em.raw_line("        }");
        em.blank();
        em.raw_line("        keys = overrideMap[selectorString];");
        em.blank();
        em.raw_line("        if (keys == null)");
        em.raw_line("        {");
        em.raw_line("            keys = [];");
        em.raw_line("            overrideMap[selectorString] = keys;");
        em.raw_line("        }");
        em.blank();
        for prop in source_ordered_props(&def.styles) {
            let name = quoted(&prop.name);
            let value = &prop.value;
            em.embed(
                ind(
                    "        ",
                    quote!(style.mx_internal::setLocalStyle($(name), $value);),
                ),
                prop.line,
            );
            let prop_name = &prop.name;
            em.line(ind("        ", quote!(keys.push($(quoted(prop_name)));)));
        }
        em.blank();
        if !def.effect_styles.is_empty() {
            em.raw_line("        effects = style.mx_internal::effects;");
            em.blank();
            em.raw_line("        if (!effects)");
            em.raw_line("        {");
            em.raw_line("            effects = style.mx_internal::effects = [];");
            em.raw_line("        }");
            em.blank();
            em.raw_line("        addedEffects = new Array();");
            em.blank();
            for effect in &def.effect_styles {
                em.line(ind("        ", quote!(effects.push($(quoted(effect)));)));
                em.line(ind(
                    "        ",
                    quote!(addedEffects.push($(quoted(effect)));),
                ));
            }
            em.blank();
            em.raw_line("        this.effectMap[selectorString] = addedEffects;");
        }
        if def.subject == "global" {
            em.raw_line("        styleManager.stylesRoot = null;");
            em.raw_line("        styleManager.initProtoChainRoots();");
            em.raw_line("        unloadGlobal = true;");
        }
    }
}

fn emit_unload_scaffolding(em: &mut Emitter) {
    em.raw_line("    public function unload():void");
    em.raw_line("    {");
    em.raw_line("        unloadOverrides();");
    em.raw_line("        unloadStyleDeclarations();");
    em.blank();
    em.raw_line("        if (unloadGlobal)");
    em.raw_line("        {");
    em.raw_line("            styleManager.stylesRoot = null;");
    em.raw_line("            styleManager.initProtoChainRoots();");
    em.raw_line("        }");
    em.raw_line("    }");
    em.blank();
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private function unloadOverrides():void");
    em.raw_line("    {");
    em.raw_line("        for (var selector:String in overrideMap)");
    em.raw_line("        {");
    em.raw_line(
        "            var style:CSSStyleDeclaration = styleManager.getStyleDeclaration(selector);",
    );
    em.blank();
    em.raw_line("            if (style != null)");
    em.raw_line("            {");
    em.raw_line("                var keys:Array = overrideMap[selector];");
    em.raw_line("                var numKeys:int;");
    em.raw_line("                var i:uint;");
    em.blank();
    em.raw_line("                if (keys != null)");
    em.raw_line("                {");
    em.raw_line("                    numKeys = keys.length;");
    em.blank();
    em.raw_line("                    for (i = 0; i < numKeys; i++)");
    em.raw_line("                    {");
    em.raw_line("                        style.mx_internal::clearOverride(keys[i]);");
    em.raw_line("                    }");
    em.raw_line("                }");
    em.blank();
    em.raw_line("                keys = effectMap[selector];");
    em.blank();
    em.raw_line("                if (keys != null)");
    em.raw_line("                {");
    em.raw_line("                    numKeys = keys.length;");
    em.raw_line("                    var index:uint;");
    em.raw_line("                    var effects:Array = style.mx_internal::effects;");
    em.blank();
    em.raw_line("                    for (i = 0; i < numKeys; i++)");
    em.raw_line("                    {");
    em.raw_line("                        index = effects.indexOf(numKeys[i]);");
    em.raw_line("                        if (index >= 0)");
    em.raw_line("                        {");
    em.raw_line("                            effects.splice(index, 1);");
    em.raw_line("                        }");
    em.raw_line("                    }");
    em.raw_line("                }");
    em.raw_line("            }");
    em.raw_line("        }");
    em.blank();
    em.raw_line("        overrideMap = null;");
    em.raw_line("        effectMap = null;");
    em.raw_line("    }");
    em.blank();
    em.raw_line("    /**");
    em.raw_line("     * @private");
    em.raw_line("     */");
    em.raw_line("    private function unloadStyleDeclarations():void");
    em.raw_line("    {");
    em.raw_line("        var numSelectors:int = selectors.length;");
    em.blank();
    em.raw_line("        for (var i:int = 0; i < numSelectors; i++)");
    em.raw_line("        {");
    em.raw_line("            var selector:String = selectors[i];");
    em.raw_line("            styleManager.clearStyleDeclaration(selector, false);");
    em.raw_line("        }");
    em.blank();
    em.raw_line("        selectors = null;");
    em.raw_line("    }");
}
