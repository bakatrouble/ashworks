//! The `_<Main>_FlexInit` mixin class (`PreLink.codegenFlexInit` port),
//! built as genco-as3 tokens (FLEX-231).

use genco::quote;
use genco_as3::helpers::{
    ArrayItem, BlockItem, ClassItem, CommentItem, ExpressionStatementItem, ForItem, FunctionItem,
    IfItem, ImportDirectiveItem, MetadataItem, Parameter, SuperCallItem, TryItem, VariableItem,
};

use super::genco_render::{Tokens, blank_line, line, quoted, seq};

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
pub fn emit_flex_init(data: &FlexInitData) -> String {
    use super::genco_render::render;

    // Package body is a BlockItem (not PackageItem imports) because
    // the reference template interleaves `TextFieldFactory;` between
    // imports; token order is preserved exactly.
    let mut body = Tokens::new();
    for name in [
        "flash.display.DisplayObject",
        "flash.utils.*",
        "mx.core.IFlexModuleFactory",
        "mx.styles.IStyleManager2",
        "mx.events.Request",
        "mx.styles.StyleManagerImpl",
        "mx.managers.systemClasses.ChildManager",
    ] {
        line(&mut body, ImportDirectiveItem::tokens(name));
    }
    line(
        &mut body,
        ImportDirectiveItem::tokens("mx.core.TextFieldFactory"),
    );
    line(
        &mut body,
        ExpressionStatementItem::tokens(&quote!(TextFieldFactory)),
    );
    // No semicolon in the reference template (`import flash.system.*`).
    line(
        &mut body,
        ImportDirectiveItem::tokens_unterminated("flash.system.*"),
    );
    for class in &data.accessibility {
        line(&mut body, ImportDirectiveItem::tokens(class));
    }
    if !data.remote_aliases.is_empty() {
        for name in [
            "flash.net.registerClassAlias",
            "flash.net.getClassByAlias",
            "mx.managers.SystemManagerGlobals",
            "mx.resources.ResourceManager",
        ] {
            line(&mut body, ImportDirectiveItem::tokens(name));
        }
    }
    for (class, _) in &data.remote_aliases {
        line(&mut body, ImportDirectiveItem::tokens(class));
    }
    if !data.effect_triggers.is_empty() {
        line(
            &mut body,
            ImportDirectiveItem::tokens("mx.effects.EffectManager"),
        );
        line(
            &mut body,
            ImportDirectiveItem::tokens("mx.core.mx_internal"),
        );
    }
    for import in services_imports(data.services.as_ref()) {
        let mut item = Tokens::new();
        item.append(import);
        line(&mut body, item);
    }

    // Class members: constructor, static init, services refs.
    let mut members = Tokens::new();
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            &data.class_name,
            &[],
            None,
            &ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[])),
        ),
    );
    blank_line(&mut members, init_function(data));
    let refs = services_refs(data.services.as_ref());
    if !refs.is_empty() {
        blank_line(&mut members, refs);
    }
    let class = ClassItem::tokens("public", &data.class_name, None, &[], &members);

    // `codegenResourceBundleMetadata(externalResourceBundleNames)`
    // (PreLink.java:891,2017-2032): sorted `[ResourceBundle]` lines,
    // then `[Mixin]`, wrapping the class.
    let mut externals: Vec<&str> = data
        .external_resource_bundles
        .iter()
        .map(String::as_str)
        .collect();
    externals.sort_unstable();
    externals.dedup();
    let mut wrapped = MetadataItem::tokens("Mixin", &[], &class);
    for bundle in externals.iter().rev() {
        wrapped = MetadataItem::tokens("ResourceBundle", &[quoted(bundle)], &wrapped);
    }
    line(&mut body, wrapped);
    render(&BlockItem::tokens("package", &body))
}

/// The static `init()` body (`codegenFlexInit` wiring sequence).
fn init_function(data: &FlexInitData) -> Tokens {
    let mut body: Vec<Tokens> = vec![
        ExpressionStatementItem::tokens(&quote!(new ChildManager(fbs))),
        VariableItem::tokens("", false, "styleManager", Some("IStyleManager2"), None),
        quote!(styleManager = new StyleManagerImpl(fbs);),
    ];
    for (trigger, event) in &data.effect_triggers {
        let trigger = quoted(trigger);
        let event = quoted(event);
        body.push(quote!(EffectManager.mx_internal::registerEffectTrigger($trigger, $event);));
    }
    if !data.accessibility.is_empty() {
        body.push(CommentItem::tokens(
            "trace(\"Flex accessibility startup: \" + Capabilities.hasAccessibility);",
        ));
        let enables: Vec<Tokens> = data
            .accessibility
            .iter()
            .map(|class| quote!($class.enableAccessibility();))
            .collect();
        body.push(IfItem::tokens(
            &quote!(Capabilities.hasAccessibility),
            &seq(&enables),
            None,
        ));
    }
    for (class, alias) in &data.remote_aliases {
        body.push(remote_alias_block(data, class, alias));
    }
    if !data.inheriting_styles.is_empty() {
        let names: Vec<Tokens> = data.inheriting_styles.iter().map(|n| quoted(n)).collect();
        body.push(VariableItem::tokens(
            "",
            false,
            "styleNames",
            Some("Array"),
            Some(&ArrayItem::tokens(&names)),
        ));
        body.push(ForItem::tokens(
            &quote!(var i:int = 0),
            &quote!(i < styleNames.length),
            &quote!(i++),
            &ExpressionStatementItem::tokens(&quote!(
                styleManager.registerInheritingStyle(styleNames[i])
            )),
        ));
    }
    if let Some(xml_init) = services_xml_init(data.services.as_ref()) {
        body.push(xml_init);
    }
    FunctionItem::tokens(
        "public static",
        "init",
        &[Parameter {
            name: "fbs",
            ty: Some("IFlexModuleFactory"),
            default: None,
        }],
        Some("void"),
        &seq(&body),
    )
}

/// Debug-only remote-alias leak trace (`codegenRemoteClassAliases`
/// debug arm): present in both the try and catch bodies.
fn debug_leak_trace(data: &FlexInitData, class: &str) -> Option<Tokens> {
    if !data.debug {
        return None;
    }
    let core = quoted("core");
    let leak = quoted("remoteClassMemoryLeak");
    let args = ArrayItem::tokens(&[
        quoted(class),
        quoted(&data.main_class),
        quoted(&data.class_name),
    ]);
    Some(IfItem::tokens(
        &quote!(fbs != SystemManagerGlobals.topLevelSystemManagers[0]),
        &quote!(trace(ResourceManager.getInstance().getString($core, $leak, $args));),
        None,
    ))
}

/// One `[RemoteClass]` alias registration (`codegenRemoteClassAliases`):
/// comment, guarded register in `try`, unconditional register in `catch`.
fn remote_alias_block(data: &FlexInitData, class: &str, alias: &str) -> Tokens {
    let register = |alias: &str, class: &str| {
        let alias = quoted(alias);
        quote!(flash.net.registerClassAlias($alias, $class);)
    };
    let mut try_body: Vec<Tokens> = vec![register(alias, class)];
    if let Some(trace) = debug_leak_trace(data, class) {
        try_body.push(trace);
    }
    let guarded = IfItem::tokens(
        &{
            let alias = quoted(alias);
            quote!(flash.net.getClassByAlias($alias) != $class)
        },
        &seq(&try_body),
        None,
    );
    let mut catch_body: Vec<Tokens> = vec![register(alias, class)];
    if let Some(trace) = debug_leak_trace(data, class) {
        catch_body.push(trace);
    }
    let try_stmt = TryItem::tokens(
        &guarded,
        &[genco_as3::helpers::Catch {
            name: "e",
            ty: "Error",
            body: &seq(&catch_body),
        }],
        None,
    );
    seq(&[CommentItem::tokens(class), try_stmt])
}
