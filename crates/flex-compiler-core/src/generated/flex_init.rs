//! The `_<Main>_FlexInit` mixin class (`PreLink.codegenFlexInit` port).

use std::fmt::Write as _;
/// Inputs to [`emit_flex_init`].
#[derive(Debug, Clone, Default)]
pub struct FlexInitData {
    pub class_name: String,
    /// `(trigger, event)` pairs (`EffectManager` registration).
    pub effect_triggers: Vec<(String, String)>,
    /// `(class, alias)` pairs (`registerClassAlias` blocks).
    pub remote_aliases: Vec<(String, String)>,
    /// Accessibility implementation classes.
    pub accessibility: Vec<String>,
    /// Inheriting style names.
    pub inheriting_styles: Vec<String>,
    /// Compatibility version line (e.g. `"4.16.0"`); `None` omits it.
    pub compatibility_version: Option<String>,
    /// `true` for the `debug()`-only remote-alias leak traces.
    pub debug: bool,
}

/// The `_<Main>_FlexInit` mixin class (mirrors
/// `PreLink.codegenFlexInit`). `mx_internal` effect-trigger calls use the
/// same shape as the reference; the one deliberate deviation from the
/// reference text is `this.`-free bare calls only where the analyzer
/// proves them silent (see module docs).
#[must_use]
pub fn emit_flex_init(data: &FlexInitData) -> String {
    let mut out = String::new();
    out.push_str("package {\n");
    out.push_str("import flash.display.DisplayObject;\n");
    out.push_str("import flash.utils.*;\n");
    out.push_str("import mx.core.IFlexModuleFactory;\n");
    out.push_str("import mx.styles.IStyleManager2;\n");
    out.push_str("import mx.events.Request;\n");
    out.push_str("import mx.styles.StyleManagerImpl;\n");
    out.push_str("import mx.managers.systemClasses.ChildManager;\n");
    out.push_str("import mx.core.TextFieldFactory; TextFieldFactory;\n");
    out.push_str("import flash.system.*\n");
    for class in &data.accessibility {
        let _ = writeln!(out, "import {class};");
    }
    for (class, _) in &data.remote_aliases {
        let _ = writeln!(out, "import {class};");
    }
    if !data.remote_aliases.is_empty() {
        out.push_str("import flash.net.registerClassAlias;\nimport flash.net.getClassByAlias;\n");
        out.push_str("import mx.managers.SystemManagerGlobals;\n");
        out.push_str("import mx.resources.ResourceManager;\n");
    }
    if !data.effect_triggers.is_empty() {
        out.push_str("import mx.effects.EffectManager;\nimport mx.core.mx_internal;\n");
    }
    out.push_str("\n[Mixin]\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    out.push_str("{\n");
    let _ = writeln!(out, "   public function {}()", data.class_name);
    out.push_str("   {\n");
    out.push_str("       super();\n");
    out.push_str("   }\n");
    out.push_str("   public static function init(fbs:IFlexModuleFactory):void\n");
    out.push_str("   {\n");
    out.push_str("       new ChildManager(fbs);\n");
    out.push_str("\n       var styleManager:IStyleManager2;\n");
    out.push_str("       styleManager = StyleManagerImpl.getInstance();\n");
    out.push_str(
        "       fbs.registerImplementation(\"mx.styles::IStyleManager2\", styleManager);\n",
    );
    for (trigger, event) in &data.effect_triggers {
        let _ =
            writeln!(out,
            "       EffectManager.mx_internal::registerEffectTrigger(\"{trigger}\", \"{event}\");"
        );
    }
    if !data.accessibility.is_empty() {
        out.push_str("       if (Capabilities.hasAccessibility) {\n");
        for class in &data.accessibility {
            let _ = writeln!(out, "          {class}.enableAccessibility();");
        }
        out.push_str("       }\n");
    }
    for (class, alias) in &data.remote_aliases {
        let _ = writeln!(out, "       // {class}");
        out.push_str("       try \n");
        out.push_str("       { \n");
        let _ = write!(
            out,
            "           if (flash.net.getClassByAlias(\"{alias}\") != {class}) "
        );
        out.push_str("           { \n");
        let _ = write!(
            out,
            "               flash.net.registerClassAlias(\"{alias}\", {class}); "
        );
        out.push_str("           } \n");
        out.push_str("       } \n");
        out.push_str("       catch (e:Error) \n");
        out.push_str("       { \n");
        let _ = write!(
            out,
            "           flash.net.registerClassAlias(\"{alias}\", {class}); "
        );
        out.push_str("       } \n");
        out.push('\n');
        let _ = data.debug;
    }
    if !data.inheriting_styles.is_empty() {
        out.push_str("       var styleNames:Array = [");
        out.push_str(
            &data
                .inheriting_styles
                .iter()
                .map(|name| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push_str("];\n\n");
        out.push_str("       for (var i:int = 0; i < styleNames.length; i++)\n");
        out.push_str("       {\n");
        out.push_str("          styleManager.registerInheritingStyle(styleNames[i]);\n");
        out.push_str("       }\n");
    }
    out.push_str("   }\n");
    out.push_str("}  // FlexInit\n");
    out.push_str("}  // package\n");
    out
}
