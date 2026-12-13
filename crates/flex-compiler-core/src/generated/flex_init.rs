//! The `_<Main>_FlexInit` mixin class (`PreLink.codegenFlexInit` port).

use std::fmt::Write as _;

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
/// Transformed services configuration for the FlexInit services block
/// (`ServicesDependenciesWrapper` output): the generated `<services>`
/// document plus the channel classes it references, in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicesConfig {
    /// The generated `<services>…</services>` document text.
    pub xml: String,
    /// Channel classes (`mx.messaging.channels.AMFChannel`, …).
    pub channels: Vec<String>,
}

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

/// Services imports after the effect-trigger imports (Java
/// `servicesDependencies.getImports()` position).
fn services_imports(out: &mut String, services: Option<&ServicesConfig>) {
    if let Some(services) = services {
        out.push_str("import mx.messaging.config.ServerConfig;\n");
        for channel in &services.channels {
            let _ = writeln!(out, "import {channel};");
        }
    }
}

/// `ServerConfig.xml = …;` assignment at the end of `init()`.
fn services_xml_init(out: &mut String, services: Option<&ServicesConfig>) {
    if let Some(services) = services {
        out.push_str("     ServerConfig.xml =\n");
        out.push_str(&services.xml);
        out.push_str(";\n");
    }
}

/// Channel static-reference vars after `init()` closes.
fn services_refs(out: &mut String, services: Option<&ServicesConfig>) {
    if let Some(services) = services {
        out.push_str("   // static references for configured channels\n");
        for channel in &services.channels {
            let short = channel.rsplit('.').next().unwrap_or(channel);
            let _ = writeln!(
                out,
                "   private static var {}_ref:{short};",
                channel.replace('.', "_")
            );
        }
    }
}

/// Transform a services-config document into the generated `<services>`
/// block (`ServicesDependencies` `getServerConfigXmlInit` shape for the
/// service/destination/channel structure): destinations keep only their
/// channel refs, channel definitions become `id`/`type` channels with
/// the first endpoint `uri` and raw `<properties>` inner text.
/// `None` when the document has no `<services>` section.
#[must_use]
pub fn services_block(content: &str) -> Option<ServicesConfig> {
    let services = element_blocks(content, "service")?;
    let mut xml = String::from("<services>\n");
    for (service_attrs, service_body) in &services {
        let Some(service_id) = xml_attr(service_attrs, "id") else {
            continue;
        };
        let _ = writeln!(xml, "\t<service id=\"{service_id}\">");
        for (dest_attrs, dest_body) in
            element_blocks(service_body, "destination").unwrap_or_default()
        {
            let Some(dest_id) = xml_attr(&dest_attrs, "id") else {
                continue;
            };
            let _ = writeln!(xml, "\t\t<destination id=\"{dest_id}\">");
            xml.push_str("\t\t\t<channels>\n");
            for (channel_attrs, _) in element_blocks(dest_body, "channel").unwrap_or_default() {
                if let Some(reference) = xml_attr(&channel_attrs, "ref") {
                    let _ = writeln!(xml, "\t\t\t\t<channel ref=\"{reference}\"/>");
                }
            }
            xml.push_str("\t\t\t</channels>\n\t\t</destination>\n");
        }
        xml.push_str("\t</service>\n");
    }
    let mut channels: Vec<String> = Vec::new();
    let definitions = element_blocks(content, "channel-definition");
    if let Some(definitions) = &definitions {
        xml.push_str("\t<channels>\n");
        for (def_attrs, def_body) in definitions {
            let (Some(id), Some(class)) = (xml_attr(def_attrs, "id"), xml_attr(def_attrs, "class"))
            else {
                continue;
            };
            if !channels.contains(&class) {
                channels.push(class.clone());
            }
            let _ = writeln!(xml, "\t\t<channel id=\"{id}\" type=\"{class}\">");
            if let Some(endpoint_attrs) = element_open_tag(def_body, "endpoint")
                && let Some(uri) = xml_attr(endpoint_attrs, "url")
            {
                let _ = writeln!(xml, "\t\t\t<endpoint uri=\"{uri}\"/>");
            }
            let properties = element_inner(def_body, "properties").unwrap_or_default();
            xml.push_str("\t\t\t<properties>\n");
            if !properties.is_empty() {
                let _ = writeln!(xml, "{properties}");
            }
            xml.push_str("\t\t\t</properties>\n\t\t</channel>\n");
        }
        xml.push_str("\t</channels>\n");
    }
    xml.push_str("</services>");
    Some(ServicesConfig { xml, channels })
}

/// First occurrence of `<name` followed by a tag boundary (so
/// `<service` does not match `<services>`).
fn tag_start(text: &str, name: &str) -> Option<usize> {
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(rel) = text[from..].find(open.as_str()) {
        let at = from + rel;
        let next = text[at + open.len()..].chars().next();
        if next.is_none_or(|c| c.is_whitespace() || c == '>' || c == '/') {
            return Some(at);
        }
        from = at + open.len();
    }
    None
}

/// `(open-tag attrs, inner body)` per `<name …>…</name>` block.
fn element_blocks<'a>(text: &'a str, name: &str) -> Option<Vec<(String, &'a str)>> {
    let open_len = name.len() + 1;
    let close = format!("</{name}>");
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = tag_start(rest, name) {
        let start = at + open_len;
        let Some(tag_end) = rest[start..].find('>') else {
            break;
        };
        let attrs = rest[start..start + tag_end].to_string();
        let inner_start = start + tag_end + 1;
        if attrs.trim_end().ends_with('/') {
            out.push((attrs, ""));
            rest = &rest[inner_start..];
            continue;
        }
        let Some(end_rel) = rest[inner_start..].find(close.as_str()) else {
            break;
        };
        out.push((attrs, &rest[inner_start..inner_start + end_rel]));
        rest = &rest[inner_start + end_rel + close.len()..];
    }
    if name == "service" && out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Open-tag attrs of the first `<name …>` in `text`.
fn element_open_tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = tag_start(text, name)?;
    let start = at + name.len() + 1;
    let end = text[start..].find('>')?;
    Some(&text[start..start + end])
}

/// Inner raw text of the first `<name>…</name>`, trimmed.
fn element_inner<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, body) = element_blocks(text, name)?.into_iter().next()?;
    Some(body.trim())
}

/// `name="value"` (either quote) from an open-tag attr string.
fn xml_attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let at = attrs.find(&needle)?;
    let rest = attrs[at + needle.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let value = &rest[1..];
    value.find(quote).map(|end| value[..end].to_string())
}
