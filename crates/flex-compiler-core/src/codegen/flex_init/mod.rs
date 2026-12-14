//! The `_<Main>_FlexInit` mixin class (`PreLink.codegenFlexInit` port).

use std::fmt::Write as _;

mod services;

pub use services::{ServicesConfig, services_block, services_harvest_roots};
use services::{services_imports, services_refs, services_xml_init};

/// `EffectManager` triggers every application's `_FlexInit` registers
/// (reference `codegenFlexInit`, measured on the 4.16.1 SDK output).
pub const DEFAULT_EFFECT_TRIGGERS: &[(&str, &str)] = &[
    ("addedEffect", "added"),
    ("creationCompleteEffect", "creationComplete"),
    ("focusInEffect", "focusIn"),
    ("focusOutEffect", "focusOut"),
    ("hideEffect", "hide"),
    ("mouseDownEffect", "mouseDown"),
    ("mouseUpEffect", "mouseUp"),
    ("moveEffect", "move"),
    ("removedEffect", "removed"),
    ("resizeEffect", "resize"),
    ("rollOutEffect", "rollOut"),
    ("rollOverEffect", "rollOver"),
    ("showEffect", "show"),
];

/// Accessibility implementation classes an application registers
/// (`accessible=true`, the SDK default).
pub const DEFAULT_ACCESSIBILITY: &[&str] = &["mx.accessibility.UIComponentAccProps"];

/// `[RemoteClass]`-style alias every application registers
/// (`flex.messaging.io.ObjectProxy` → `mx.utils.ObjectProxy`).
pub const DEFAULT_REMOTE_ALIASES: &[(&str, &str)] =
    &[("mx.utils.ObjectProxy", "flex.messaging.io.ObjectProxy")];

/// Inheriting style names the SDK's application `_FlexInit` registers, in
/// the reference's emitted order (Java `HashMap` iteration order).
pub const DEFAULT_INHERITING_STYLES: &[&str] = &[
    "paragraphStartIndent",
    "breakOpportunity",
    "kerning",
    "alternatingItemColors",
    "wordSpacing",
    "leading",
    "fontAntiAliasType",
    "containerBreakBefore",
    "cffHinting",
    "contentBackgroundAlpha",
    "fontFamily",
    "digitCase",
    "containerBreakAfter",
    "clearFloats",
    "paragraphEndIndent",
    "layoutDirection",
    "ligatureLevel",
    "downColor",
    "dropShadowColor",
    "fontWeight",
    "interactionMode",
    "dominantBaseline",
    "textAlign",
    "accentColor",
    "justificationStyle",
    "fontSharpness",
    "whiteSpaceCollapse",
    "contentBackgroundColor",
    "textDecoration",
    "fontLookup",
    "fontStyle",
    "columnBreakAfter",
    "chromeColor",
    "digitWidth",
    "focusColor",
    "themeColor",
    "listAutoPadding",
    "blockProgression",
    "listStyleType",
    "fontSize",
    "columnBreakBefore",
    "textAlignLast",
    "trackingRight",
    "fontGridFitType",
    "paragraphSpaceAfter",
    "showErrorSkin",
    "errorColor",
    "justificationRule",
    "color",
    "backgroundDisabledColor",
    "textShadowColor",
    "unfocusedTextSelectionColor",
    "paragraphSpaceBefore",
    "textIndent",
    "textAlpha",
    "locale",
    "baselineShift",
    "fontThickness",
    "touchDelay",
    "textShadowAlpha",
    "renderingMode",
    "textJustify",
    "textRotation",
    "tabStops",
    "direction",
    "firstBaselineOffset",
    "lineThrough",
    "symbolColor",
    "focusedTextSelectionColor",
    "letterSpacing",
    "disabledColor",
    "alignmentBaseline",
    "trackingLeft",
    "rollOverColor",
    "listStylePosition",
    "inactiveTextSelectionColor",
    "lineHeight",
    "leadingModel",
    "showErrorTip",
    "typographicCase",
];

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
    /// Services block (`ServerConfig.xml` + channel refs); `None` when
    /// no `-compiler.services` document was readable.
    pub services: Option<ServicesConfig>,
    /// `true` for the `debug()`-only remote-alias leak traces.
    pub debug: bool,
    /// Main definition name (`Configuration.getMainDefinition()`) used
    /// in the debug-only remote-alias leak trace argument array.
    pub main_class: String,
    /// External resource bundle names (`PreLink.processResourceBundleNames`
    /// external arm, `flex2/tools/PreLink.java:848-865`), emitted sorted
    /// as `[ResourceBundle("…")]` metadata before `[Mixin]`
    /// (`codegenResourceBundleMetadata`/`codegenFlexInit`, `:2017-2032,891`).
    pub external_resource_bundles: Vec<String>,
}

/// The `_<Main>_FlexInit` mixin class (mirrors
/// `PreLink.codegenFlexInit`). `mx_internal` effect-trigger calls use the
/// same shape as the reference; the one deliberate deviation from the
/// reference text is `this.`-free bare calls only where the analyzer
/// proves them silent (see module docs).
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "flat codegenFlexInit template walk (single emission sequence)"
)]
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
    if !data.remote_aliases.is_empty() {
        out.push_str("import flash.net.registerClassAlias;\nimport flash.net.getClassByAlias;\n");
        out.push_str("import mx.managers.SystemManagerGlobals;\n");
        out.push_str("import mx.resources.ResourceManager;\n");
    }
    for (class, _) in &data.remote_aliases {
        let _ = writeln!(out, "import {class};");
    }
    if !data.effect_triggers.is_empty() {
        out.push_str("import mx.effects.EffectManager;\nimport mx.core.mx_internal;\n");
    }
    services_imports(&mut out, data.services.as_ref());
    // `codegenResourceBundleMetadata(externalResourceBundleNames)`
    // (PreLink.java:891,2017-2032): sorted `[ResourceBundle]` lines.
    let mut externals: Vec<&str> = data
        .external_resource_bundles
        .iter()
        .map(String::as_str)
        .collect();
    externals.sort_unstable();
    externals.dedup();
    for bundle in externals {
        let _ = writeln!(out, "[ResourceBundle(\"{bundle}\")]");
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
    out.push_str("       var styleManager:IStyleManager2;\n");
    out.push_str("       styleManager = new StyleManagerImpl(fbs);\n");
    for (trigger, event) in &data.effect_triggers {
        let _ = writeln!(
            out,
            "       EffectManager.mx_internal::registerEffectTrigger(\"{trigger}\", \"{event}\");"
        );
    }
    if !data.accessibility.is_empty() {
        out.push_str(
            "       // trace(\"Flex accessibility startup: \" + Capabilities.hasAccessibility);\n",
        );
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
        let _ = writeln!(
            out,
            "           if (flash.net.getClassByAlias(\"{alias}\") != {class}) "
        );
        out.push_str("           { \n");
        let _ = writeln!(
            out,
            "               flash.net.registerClassAlias(\"{alias}\", {class}); "
        );
        if data.debug {
            // Java `codegenRemoteClassAliases` debug-only leak trace.
            out.push_str(
                "               if (fbs != SystemManagerGlobals.topLevelSystemManagers[0]) \n",
            );
            out.push_str("               { \n");
            out.push_str(
                "                   trace(ResourceManager.getInstance().getString( \"core\", \n",
            );
            out.push_str("                         \"remoteClassMemoryLeak\",\n");
            let _ = writeln!(
                out,
                "                         [\"{class}\",\"{}\",\"{}\"]));",
                data.main_class, data.class_name
            );
            out.push_str("               } \n");
        }
        out.push_str("           } \n");
        out.push_str("       } \n");
        out.push_str("       catch (e:Error) \n");
        out.push_str("       { \n");
        let _ = writeln!(
            out,
            "           flash.net.registerClassAlias(\"{alias}\", {class}); "
        );
        if data.debug {
            out.push_str(
                "           if (fbs != SystemManagerGlobals.topLevelSystemManagers[0]) \n",
            );
            out.push_str("           { \n");
            out.push_str(
                "               trace(ResourceManager.getInstance().getString( \"core\", \n",
            );
            out.push_str("                     \"remoteClassMemoryLeak\",\n");
            let _ = writeln!(
                out,
                "                     [\"{class}\",\"{}\",\"{}\"]));",
                data.main_class, data.class_name
            );
            out.push_str("           } \n");
        }
        out.push_str("       } \n");
        out.push('\n');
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
    services_xml_init(&mut out, data.services.as_ref());
    out.push_str("   }\n");
    services_refs(&mut out, data.services.as_ref());
    out.push_str("}  // FlexInit\n");
    out.push_str("}  // package\n");
    out
}
