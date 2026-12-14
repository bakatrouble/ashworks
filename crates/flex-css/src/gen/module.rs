//! `StyleModule.vm` port: runtime style module.

use crate::model::StyleSheet;

use super::CodegenOptions;
use super::defs::build_style_defs;
use super::embeds::{collect_embeds, collect_imports, font_face_embeds_with_path};
use super::emit::{EmitOutput, Emitter, emit_at_embeds, emit_selector_ancestor};
use super::ir::{StyleDefIr, hashmap_ordered_props};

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
    em.line("package");
    em.line("{");
    em.line("import flash.system.Security;");
    em.line("import flash.text.Font;");
    em.line("import mx.core.mx_internal;");
    em.line("import mx.modules.ModuleBase;");
    if opts.advanced {
        em.line("import mx.styles.CSSCondition;");
        em.line("import mx.styles.CSSSelector;");
    }
    em.line("import mx.styles.CSSStyleDeclaration;");
    em.line("import mx.styles.StyleManager;");
    em.line("import mx.styles.IStyleManager2;");
    em.line("import mx.styles.IStyleModule;");
    em.blank();
    em.blank();
    for import in &imports {
        em.embed(&format!("import {};", import.path), import.line);
    }
    em.blank();
    em.line("[ExcludeClass]");
    em.line(&format!(
        "public class {} extends ModuleBase implements IStyleModule",
        opts.module_name
    ));
    em.line("{");
    emit_module_vars(&mut em);
    em.line("    ");
    emit_at_embeds(&mut em, &embeds);
    em.blank();
    em.line(&format!("    public function {}()", opts.module_name));
    em.line("    {");
    em.line("        super();");
    em.line("    }");
    em.line("    ");
    em.line("    public function setStyleDeclarations(styleManager:IStyleManager2):void");
    em.line("    {");
    em.line("        if (styleManager == null)");
    em.line("            styleManager = StyleManager.getStyleManager(null);");
    em.blank();
    em.line("        this.styleManager = styleManager;");
    em.line("        ");
    if opts.advanced {
        em.line("        var conditions:Array;");
        em.line("        var condition:CSSCondition;");
        em.line("        var selector:CSSSelector;");
    }
    em.line("        var style:CSSStyleDeclaration;");
    em.line("        var keys:Array;");
    em.line("        var selectorString:String;");
    em.line("        var effects:Array;");
    em.line("        var addedEffects:Array;");
    em.blank();
    if opts.advanced {
        emit_style_module_advanced_body(&mut em, &defs);
    } else {
        emit_style_module_legacy_body(&mut em, &defs);
    }
    for embed in &font_embeds {
        em.line(&format!("        Font.registerFont({});", embed.prop_name));
    }
    em.line("    }");
    em.blank();
    emit_unload_scaffolding(&mut em);
    em.line("}");
    em.blank();
    em.line("}");
    em.finish()
}

/// The fixed private-var + `allowDomains` block of the module shell.
fn emit_module_vars(em: &mut Emitter) {
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private var selectors:Array = [];");
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private var overrideMap:Object = {};");
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private var effectMap:Object = {};");
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private var unloadGlobal:Boolean;");
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private var styleManager:IStyleManager2;");
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private static var domainsAllowed:Boolean = allowDomains();");
    em.blank();
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private static function allowDomains():Boolean");
    em.line("    {");
    em.line("        // allowDomain not allowed in AIR");
    em.line("        if (Security.sandboxType != \"application\")");
    em.line("            Security.allowDomain(\"*\");");
    em.line("        return true;");
    em.line("    }");
}

fn emit_style_module_advanced_body(em: &mut Emitter, defs: &[StyleDefIr]) {
    for def in defs {
        for decl in &def.declarations {
            em.line("        selector = null;");
            em.line("        conditions = null;");
            emit_selector_ancestor(em, &decl.chain);
            em.line(&format!("        // {}", decl.selector_text));
            em.line(&format!(
                "        selectorString = \"{}\";",
                decl.selector_text
            ));
            em.line("        style = styleManager.getStyleDeclaration(selectorString);");
            em.line("        if (!style)");
            em.line("        {");
            em.line("            style = new CSSStyleDeclaration(selector, styleManager);");
            em.line("            selectors.push(selectorString);");
            em.line("        }");
            em.blank();
            em.line("        keys = overrideMap[selectorString];");
            em.blank();
            em.line("        if (keys == null)");
            em.line("        {");
            em.line("            keys = [];");
            em.line("            overrideMap[selectorString] = keys;");
            em.line("        }");
            em.blank();
            for block in &decl.blocks {
                let guarded = block.media.is_some();
                if let Some(media) = &block.media {
                    em.line(&format!(
                        "        if (styleManager.acceptMediaList(\"{media}\"))"
                    ));
                    em.line("        {");
                }
                for prop in hashmap_ordered_props(&block.props) {
                    let text = format!(
                        "        style.mx_internal::setLocalStyle('{}', {});",
                        prop.name, prop.value
                    );
                    em.embed(&text, prop.line);
                    em.line(&format!("        keys.push(\"{}\");", prop.name));
                }
                if guarded {
                    em.line("        }");
                }
            }
            em.blank();
            if decl.has_effect_styles() {
                em.line("        addedEffects = new Array();");
                em.line("        effects = style.mx_internal::effects;");
                em.line("        if (!effects)");
                em.line("        {");
                em.line("            effects = style.mx_internal::effects = [];");
                em.line("        }");
                em.blank();
                for block in &decl.blocks {
                    if block.effects.is_empty() {
                        continue;
                    }
                    let guarded = block.media.is_some();
                    if let Some(media) = &block.media {
                        em.line(&format!(
                            "        if (styleManager.acceptMediaList(\"{media}\"))"
                        ));
                        em.line("        {");
                    }
                    for effect in &block.effects {
                        em.line(&format!("          effects.push(\"{effect}\");"));
                        em.line(&format!("          addedEffects.push(\"{effect}\");"));
                    }
                    if guarded {
                        em.line("        }");
                    }
                }
                em.line("        this.effectMap[selectorString] = addedEffects;");
            }
            em.blank();
        }
        if def.subject == "global" {
            em.blank();
            em.line("        styleManager.stylesRoot = null;");
            em.line("        styleManager.initProtoChainRoots();");
            em.line("        unloadGlobal = true;");
            em.blank();
        }
    }
}

fn emit_style_module_legacy_body(em: &mut Emitter, defs: &[StyleDefIr]) {
    for def in defs {
        let type_name = def.type_name();
        if def.is_type_selector || def.subject == "global" || def.subject == "*" {
            em.line(&format!("        selectorString = \"{type_name}\";"));
        } else {
            em.line(&format!("        selectorString = \".{type_name}\";"));
        }
        em.blank();
        em.line("        style = styleManager.getStyleDeclaration(selectorString);");
        em.blank();
        em.line("        if (!style)");
        em.line("        {");
        em.line("            style = new CSSStyleDeclaration(null, styleManager);");
        em.line("            styleManager.setStyleDeclaration(selectorString, style, false);");
        em.line("            selectors.push(selectorString);");
        em.line("        }");
        em.blank();
        em.line("        keys = overrideMap[selectorString];");
        em.blank();
        em.line("        if (keys == null)");
        em.line("        {");
        em.line("            keys = [];");
        em.line("            overrideMap[selectorString] = keys;");
        em.line("        }");
        em.blank();
        for prop in hashmap_ordered_props(&def.styles) {
            let text = format!(
                "        style.mx_internal::setLocalStyle('{}', {});",
                prop.name, prop.value
            );
            em.embed(&text, prop.line);
            em.line(&format!("        keys.push(\"{}\");", prop.name));
        }
        em.blank();
        if !def.effect_styles.is_empty() {
            em.line("        effects = style.mx_internal::effects;");
            em.blank();
            em.line("        if (!effects)");
            em.line("        {");
            em.line("            effects = style.mx_internal::effects = [];");
            em.line("        }");
            em.blank();
            em.line("        addedEffects = new Array();");
            em.blank();
            for effect in &def.effect_styles {
                em.line(&format!("        effects.push(\"{effect}\");"));
                em.line(&format!("        addedEffects.push(\"{effect}\");"));
            }
            em.blank();
            em.line("        this.effectMap[selectorString] = addedEffects;");
        }
        if def.subject == "global" {
            em.line("        styleManager.stylesRoot = null;");
            em.line("        styleManager.initProtoChainRoots();");
            em.line("        unloadGlobal = true;");
        }
    }
}

fn emit_unload_scaffolding(em: &mut Emitter) {
    em.line("    public function unload():void");
    em.line("    {");
    em.line("        unloadOverrides();");
    em.line("        unloadStyleDeclarations();");
    em.blank();
    em.line("        if (unloadGlobal)");
    em.line("        {");
    em.line("            styleManager.stylesRoot = null;");
    em.line("            styleManager.initProtoChainRoots();");
    em.line("        }");
    em.line("    }");
    em.blank();
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private function unloadOverrides():void");
    em.line("    {");
    em.line("        for (var selector:String in overrideMap)");
    em.line("        {");
    em.line(
        "            var style:CSSStyleDeclaration = styleManager.getStyleDeclaration(selector);",
    );
    em.blank();
    em.line("            if (style != null)");
    em.line("            {");
    em.line("                var keys:Array = overrideMap[selector];");
    em.line("                var numKeys:int;");
    em.line("                var i:uint;");
    em.blank();
    em.line("                if (keys != null)");
    em.line("                {");
    em.line("                    numKeys = keys.length;");
    em.blank();
    em.line("                    for (i = 0; i < numKeys; i++)");
    em.line("                    {");
    em.line("                        style.mx_internal::clearOverride(keys[i]);");
    em.line("                    }");
    em.line("                }");
    em.blank();
    em.line("                keys = effectMap[selector];");
    em.blank();
    em.line("                if (keys != null)");
    em.line("                {");
    em.line("                    numKeys = keys.length;");
    em.line("                    var index:uint;");
    em.line("                    var effects:Array = style.mx_internal::effects;");
    em.blank();
    em.line("                    for (i = 0; i < numKeys; i++)");
    em.line("                    {");
    em.line("                        index = effects.indexOf(numKeys[i]);");
    em.line("                        if (index >= 0)");
    em.line("                        {");
    em.line("                            effects.splice(index, 1);");
    em.line("                        }");
    em.line("                    }");
    em.line("                }");
    em.line("            }");
    em.line("        }");
    em.blank();
    em.line("        overrideMap = null;");
    em.line("        effectMap = null;");
    em.line("    }");
    em.blank();
    em.line("    /**");
    em.line("     * @private");
    em.line("     */");
    em.line("    private function unloadStyleDeclarations():void");
    em.line("    {");
    em.line("        var numSelectors:int = selectors.length;");
    em.blank();
    em.line("        for (var i:int = 0; i < numSelectors; i++)");
    em.line("        {");
    em.line("            var selector:String = selectors[i];");
    em.line("            styleManager.clearStyleDeclaration(selector, false);");
    em.line("        }");
    em.blank();
    em.line("        selectors = null;");
    em.line("    }");
}
