//! Class tail scaffolding: fixed `ClassDef.vm` blocks.

use super::render::{doc_block, indented, quoted, signature_tokens, var_tokens};
use super::values::StyleRule;
use super::{Emitter, EventMethod};

/// `_StylesInit` rule bodies (`ImplementationGenerator`
/// `generateStylesInitFunction`, ImplementationGenerator.java:
/// 2799-2938): one `CSSSelector` chain + `CSSStyleDeclaration` +
/// factory per advanced declaration, in subject-bucket order.
/// The constructor identifiers are string-qualified
/// (`"mx.styles"::CSSSelector`): Java's
/// `ImplementationGenerator.generateIfNullStyleDeclaration`
/// (`ImplementationGenerator.java:1740,1779`) and
/// `generateSelectorAncestor` (`:2376,2413`) build them via
/// `AbstractSyntaxTreeUtil.generateResolvedIdentifier`
/// (`AbstractSyntaxTreeUtil.java:922-937`), whose hand-made
/// `NamespaceValue` never carries the package flag and therefore
/// emits as a plain `ConstantNamespace`
/// (`ActionBlockEmitter.java:583-605`).
fn emit_selector_chain(e: &mut Emitter, chain: &[ash_css::r#gen::SelectorNodeIr]) {
    // `generateSelectorAncestor` (:2350-2435): ancestors first;
    // typeless nodes reset `conditions = null`, conditioned
    // nodes build `[]` + pushes.
    for node in chain {
        if node.conditions.is_empty() {
            e.push_line(&indented("        ", "conditions = null;"));
        } else {
            e.push_line(&indented("        ", "conditions = [];"));
            for (kind, value) in &node.conditions {
                e.push_line(&indented(
                    "        ",
                    &format!(
                        "condition = new {}::CSSCondition({}, {});",
                        quoted("mx.styles"),
                        quoted(kind),
                        quoted(value)
                    ),
                ));
                e.push_line(&indented("        ", "conditions.push(condition);"));
            }
        }
        e.push_line(&indented(
            "        ",
            &format!(
                "selector = new {}::CSSSelector({}, conditions, selector);",
                quoted("mx.styles"),
                quoted(&node.value)
            ),
        ));
    }
}

fn emit_style_factory(e: &mut Emitter, rule: &StyleRule) {
    // `generateIfNullStyleFactory` (:1833-1872) runs only when
    // the declaration has properties (`StyleDeclaration.
    // hasProperties`, any non-empty block); properties emit in
    // source order (independent assignments).
    if rule.blocks.iter().any(|block| !block.props.is_empty()) {
        e.push_line(&indented("        ", "if (style.factory == null)"));
        e.push_line(&super::render::open_brace("        "));
        e.push_line(&indented("            ", "style.factory = function():void"));
        e.push_line(&super::render::open_brace("            "));
        for block in &rule.blocks {
            let indent = if block.media.is_some() {
                e.push_line(&indented(
                    "                ",
                    &format!(
                        "if (styleManager.acceptMediaList({}",
                        quoted(block.media.as_deref().unwrap_or_default())
                    ),
                ));
                e.push_line(&super::render::open_brace("                "));
                "                    "
            } else {
                "                "
            };
            for prop in ash_css::r#gen::source_ordered_props(&block.props) {
                let name = &prop.name;
                let value = &prop.value;
                e.push_line(&indented(indent, &format!("this.{name} = {value};")));
            }
            if block.media.is_some() {
                e.push_line(&super::render::close_brace("                "));
            }
        }
        e.push_line(&super::render::punct_line("            ", "};"));
        e.push_line(&super::render::close_brace("        "));
    }
}

pub(crate) fn emit_style_rules(e: &mut Emitter, style_rules: &[StyleRule]) {
    for rule in style_rules {
        e.push_line(&indented("        ", "selector = null;"));
        e.push_line(&indented("        ", "conditions = null;"));
        emit_selector_chain(e, &rule.chain);
        e.push_line(&format!("        // {}", rule.selector_text));
        e.push_line(&indented(
            "        ",
            &format!(
                "style = styleManager.getStyleDeclaration({});",
                quoted(&rule.selector_text)
            ),
        ));
        e.push_line(&indented("        ", "if (!style)"));
        e.push_line(&super::render::open_brace("        "));
        e.push_line(&indented(
            "            ",
            &format!(
                "style = new {}::CSSStyleDeclaration(selector, styleManager);",
                quoted("mx.styles")
            ),
        ));
        e.push_line(&super::render::close_brace("        "));
        emit_style_factory(e, rule);
        // Effect styles (`generateEffectsInitializer` +
        // `generateIfNullEffectsAndPushes`, :1566/:1650-1710).
        if rule.blocks.iter().any(|block| !block.effects.is_empty()) {
            e.push_line(&indented(
                "        ",
                "effects = style.mx_internal::effects;",
            ));
            e.push_line(&indented("        ", "if (!effects)"));
            e.push_line(&super::render::open_brace("        "));
            e.push_line(&indented(
                "            ",
                "effects = style.mx_internal::effects = [];",
            ));
            e.push_line(&super::render::close_brace("        "));
            for block in &rule.blocks {
                if block.effects.is_empty() {
                    continue;
                }
                let indent = if block.media.is_some() {
                    e.push_line(&indented(
                        "        ",
                        &format!(
                            "if (styleManager.acceptMediaList({}",
                            quoted(block.media.as_deref().unwrap_or_default())
                        ),
                    ));
                    e.push_line(&super::render::open_brace("        "));
                    "            "
                } else {
                    "        "
                };
                for effect in &block.effects {
                    e.push_line(&indented(
                        indent,
                        &format!("effects.push({});", quoted(effect)),
                    ));
                }
                if block.media.is_some() {
                    e.push_line(&super::render::close_brace("        "));
                }
            }
        }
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
    style_inits: &[super::Frag],
    renderer: bool,
    styles_init: bool,
) {
    emit_module_factory(e, class_name, style_inits, renderer, styles_init);
}

pub(crate) fn emit_module_factory(
    e: &mut Emitter,
    class_name: &str,
    style_inits: &[super::Frag],
    renderer: bool,
    styles_init: bool,
) {
    e.push_blank();
    e.push_line(&doc_block(&["    /**", "     * @private", "     **/ "]));
    e.push_line(&indented(
        "    ",
        var_tokens(
            "private",
            "__moduleFactoryInitialized",
            Some("Boolean"),
            Some("false"),
        ),
    ));
    e.push_blank();
    e.push_line(&doc_block(&[
        "    /**",
        "     * @private",
        "     * Override the module factory so we can defer setting style declarations",
        "     * until a module factory is set. Without the correct module factory set",
        "     * the style declaration will end up in the wrong style manager.",
        "     **/ ",
    ]));
    e.push_line(&indented(
        "    ",
        signature_tokens(
            "override public",
            "set moduleFactory",
            &[("factory", Some("IFlexModuleFactory"))],
            Some("void"),
        ),
    ));
    e.push_line(&super::render::open_brace("    "));
    e.push_line(&indented("        ", "super.moduleFactory = factory;"));
    e.push_line("        ");
    e.push_line(&indented("        ", "if (__moduleFactoryInitialized)"));
    e.push_line(&indented("            ", "return;"));
    e.push_blank();
    e.push_line(&indented("        ", "__moduleFactoryInitialized = true;"));
    e.push_blank();
    e.push_blank();
    e.push_line(&indented("        ", "// our style settings"));
    if style_inits.is_empty() {
        e.push_blank();
        e.push_blank();
    } else {
        e.push_line(&indented("        ", "//  initialize component styles"));
        e.push_line(&indented("        ", "if (!this.styleDeclaration)"));
        e.push_line(&super::render::open_brace("        "));
        // String-qualified for the plain-`Namespace` kind: Java's
        // `generateStyleDeclarationIfStatement`
        // (`ImplementationGenerator.java:2685-2686`) constructs via
        // `generateResolvedIdentifier` (see `emit_style_rules`).
        e.push_line(&indented(
            "            ",
            &format!(
                "this.styleDeclaration = new {}::CSSStyleDeclaration(null, styleManager);",
                quoted("mx.styles")
            ),
        ));
        e.push_line(&super::render::close_brace("        "));
        e.push_blank();
        e.push_line(&indented(
            "        ",
            "this.styleDeclaration.defaultFactory = function():void",
        ));
        e.push_line(&super::render::open_brace("        "));
        for init in style_inits {
            e.push_line(&indented("            ", init));
        }
        e.push_line(&super::render::punct_line("        ", "};"));
        e.push_blank();
        e.push_blank();
    }
    // `ClassDefLib.vm:145,179`: the ambient call is guarded by the same
    // `styleDefs.size() > 0 || isFlexApplication` condition that emits the
    // function (`ClassDefLib.vm:587`).
    if styles_init && !renderer {
        e.push_line(&indented("        ", "// ambient styles"));
        let init_fn = format!("_{class_name}_StylesInit");
        e.push_line(&indented("        ", &format!("mx_internal::{init_fn}();")));
    }
    e.push_blank();
    e.push_line("                         ");
    e.push_line(&super::render::close_brace("    "));
    e.push_line(" ");
}

/// `initialize()` override: Halo roots install the document descriptor
/// first (`describeVisualChildren && isContainer`); Spark roots just
/// chain up. No leading blank: the moduleFactory ` ` line (or the
/// constructor `}` for non-module roots) precedes directly.
pub(crate) fn emit_initialize(e: &mut Emitter, halo: bool) {
    e.push_line(&doc_block(&["    /**", "     * @private", "     **/"]));
    e.push_line(&indented(
        "    ",
        signature_tokens("override public", "initialize", &[], Some("void")),
    ));
    e.push_line(&super::render::open_brace("    "));
    if halo {
        e.push_line(&indented(
            "        ",
            "mx_internal::setDocumentDescriptor(_documentDescriptor_);",
        ));
        e.push_blank();
        e.push_blank();
    } else {
        e.push_blank();
        e.push_blank();
    }
    e.push_line(&indented("        ", "super.initialize();"));
    e.push_line(&super::render::close_brace("    "));
}

/// One event-handler method: `__id_event` (component) or
/// `___Class_TagN_event` (root), with a col-0 `@private` JSDoc and the
/// verbatim handler body.
pub(crate) fn emit_event_method(e: &mut Emitter, method: &EventMethod) {
    e.push_line(&doc_block(&["/**", " * @private", " **/"]));
    let event_sig = signature_tokens(
        "public",
        &method.name,
        &[("event", Some(method.event_ty.as_str()))],
        Some("void"),
    );
    // Signature, braces and body all carry the owning element's
    // line (AST-mode `EventHandler` position, not the attribute's
    // line): the entry flush, the body flush and the implicit-return
    // flush (closing-brace line) land there in the reference.
    let mxml_line = usize::try_from(method.line).unwrap_or(0);
    e.embed_line(&event_sig, mxml_line);
    e.embed_text("{", mxml_line);
    for line in method.body.split('\n') {
        e.embed_line(&indented("\t", line), mxml_line);
    }
    e.embed_text("}", mxml_line);
}

/// `_bindings` / `_watchers` / `_bindingsByDestination` /
/// `_bindingsBeginWithWord` fields (binding support tail, with the
/// reference initializers).
pub(crate) fn emit_binding_vars(e: &mut Emitter) {
    for (fixed_name, fixed_ty, fixed_init) in [
        ("_bindings", "Array", "[]"),
        ("_watchers", "Array", "[]"),
        ("_bindingsByDestination", "Object", "{}"),
        ("_bindingsBeginWithWord", "Object", "{}"),
    ] {
        e.push_line(&doc_block(&["    /**", "     * @private", "     **/"]));
        e.push_line(&indented(
            "    ",
            var_tokens("mx_internal", fixed_name, Some(fixed_ty), Some(fixed_init)),
        ));
    }
    e.push_blank();
}
