//! Class tail scaffolding: fixed `ClassDef.vm` blocks.

use super::values::StyleRule;
use super::{Emitter, EventMethod};

/// `_StylesInit` rule bodies (`StyleDef.vm` shape): one
/// `CSSSelector` + `CSSStyleDeclaration` + factory per type selector.
/// The two constructor identifiers are string-qualified
/// (`"mx.styles"::CSSSelector`): Java's
/// `ImplementationGenerator.generateIfNullStyleDeclaration`
/// (`ImplementationGenerator.java:1740,1779`) and
/// `generateSelectorAncestor` (`:2376,2413`) build them via
/// `AbstractSyntaxTreeUtil.generateResolvedIdentifier`
/// (`AbstractSyntaxTreeUtil.java:922-937`), whose hand-made
/// `NamespaceValue` never carries the package flag and therefore
/// emits as a plain `ConstantNamespace`
/// (`ActionBlockEmitter.java:583-605`).
pub(crate) fn emit_style_rules(e: &mut Emitter, style_rules: &[StyleRule]) {
    for rule in style_rules {
        e.push_line("        selector = null;");
        e.push_line("        conditions = null;");
        e.push_line(&format!(
            "        selector = new \"mx.styles\"::CSSSelector(\"{}\", conditions, selector);",
            rule.selector
        ));
        e.push_line(&format!("        // {}", rule.selector));
        e.push_line(&format!(
            "        style = styleManager.getStyleDeclaration(\"{}\");",
            rule.selector
        ));
        e.push_line("        if (!style)");
        e.push_line("        {");
        e.push_line(
            "            style = new \"mx.styles\"::CSSStyleDeclaration(selector, styleManager);",
        );
        e.push_line("        }");
        e.push_line("        if (style.factory == null)");
        e.push_line("        {");
        e.push_line("            style.factory = function():void");
        e.push_line("            {");
        for (k, v) in &rule.declarations {
            e.push_line(&format!("                this.{k} = {v};"));
        }
        e.push_line("            };");
        e.push_line("        }");
        e.push_blank();
    }
}

/// Module-root `moduleFactory` override (`emitComponentInitializers_2`):
/// defers `_StylesInit` until a module factory is set. Root style
/// initializers (like a root `backgroundColor`) ride in the
/// `styleDeclaration` guard (`emitComponentStyleSettings`).
/// Short call-site alias for the assembly pass (keeps its file under the
/// line cap).
pub(crate) fn emit_module(
    e: &mut Emitter,
    class_name: &str,
    style_inits: &[String],
    renderer: bool,
    styles_init: bool,
) {
    emit_module_factory(e, class_name, style_inits, renderer, styles_init);
}

pub(crate) fn emit_module_factory(
    e: &mut Emitter,
    class_name: &str,
    style_inits: &[String],
    renderer: bool,
    styles_init: bool,
) {
    e.push_blank();
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     **/ ");
    e.push_line("    private var __moduleFactoryInitialized:Boolean = false;");
    e.push_blank();
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     * Override the module factory so we can defer setting style declarations");
    e.push_line("     * until a module factory is set. Without the correct module factory set");
    e.push_line("     * the style declaration will end up in the wrong style manager.");
    e.push_line("     **/ ");
    e.push_line("    override public function set moduleFactory(factory:IFlexModuleFactory):void");
    e.push_line("    {");
    e.push_line("        super.moduleFactory = factory;");
    e.push_line("        ");
    e.push_line("        if (__moduleFactoryInitialized)");
    e.push_line("            return;");
    e.push_blank();
    e.push_line("        __moduleFactoryInitialized = true;");
    e.push_blank();
    e.push_blank();
    e.push_line("        // our style settings");
    if style_inits.is_empty() {
        e.push_blank();
        e.push_blank();
    } else {
        e.push_line("        //  initialize component styles");
        e.push_line("        if (!this.styleDeclaration)");
        e.push_line("        {");
        // String-qualified for the plain-`Namespace` kind: Java's
        // `generateStyleDeclarationIfStatement`
        // (`ImplementationGenerator.java:2685-2686`) constructs via
        // `generateResolvedIdentifier` (see `emit_style_rules`).
        e.push_line(
            "            this.styleDeclaration = new \"mx.styles\"::CSSStyleDeclaration(null, styleManager);",
        );
        e.push_line("        }");
        e.push_blank();
        e.push_line("        this.styleDeclaration.defaultFactory = function():void");
        e.push_line("        {");
        for init in style_inits {
            e.push_line(&format!("            {init}"));
        }
        e.push_line("        };");
        e.push_blank();
        e.push_blank();
    }
    // `ClassDefLib.vm:145,179`: the ambient call is guarded by the same
    // `styleDefs.size() > 0 || isFlexApplication` condition that emits the
    // function (`ClassDefLib.vm:587`).
    if styles_init && !renderer {
        e.push_line("        // ambient styles");
        e.push_line(&format!("        mx_internal::_{class_name}_StylesInit();"));
    }
    e.push_blank();
    e.push_line("                         ");
    e.push_line("    }");
    e.push_line(" ");
}

/// `initialize()` override: Halo roots install the document descriptor
/// first (`describeVisualChildren && isContainer`); Spark roots just
/// chain up. No leading blank: the moduleFactory ` ` line (or the
/// constructor `}` for non-module roots) precedes directly.
pub(crate) fn emit_initialize(e: &mut Emitter, halo: bool) {
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     **/");
    e.push_line("    override public function initialize():void");
    e.push_line("    {");
    if halo {
        e.push_line("        mx_internal::setDocumentDescriptor(_documentDescriptor_);");
        e.push_blank();
        e.push_blank();
    } else {
        e.push_blank();
        e.push_blank();
    }
    e.push_line("        super.initialize();");
    e.push_line("    }");
}

/// One event-handler method: `__id_event` (component) or
/// `___Class_TagN_event` (root), with a col-0 `@private` JSDoc and the
/// verbatim handler body.
pub(crate) fn emit_event_method(e: &mut Emitter, method: &EventMethod) {
    e.push_line("/**");
    e.push_line(" * @private");
    e.push_line(" **/");
    e.push_line(&format!(
        "public function {}(event:{}):void",
        method.name, method.event_ty
    ));
    e.push_line("{");
    for line in method.body.split('\n') {
        e.push_line(&format!("\t{line}"));
    }
    e.push_line("}");
}

/// `_bindings` / `_watchers` / `_bindingsByDestination` /
/// `_bindingsBeginWithWord` fields (binding support tail, with the
/// reference initializers).
pub(crate) fn emit_binding_vars(e: &mut Emitter) {
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     **/");
    e.push_line("    mx_internal var _bindings : Array = [];");
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     **/");
    e.push_line("    mx_internal var _watchers : Array = [];");
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     **/");
    e.push_line("    mx_internal var _bindingsByDestination : Object = {};");
    e.push_line("    /**");
    e.push_line("     * @private");
    e.push_line("     **/");
    e.push_line("    mx_internal var _bindingsBeginWithWord : Object = {};");
    e.push_blank();
}
