//! Class tail scaffolding: fixed `ClassDef.vm` blocks.

use genco::quote;

use super::genco_render::{indented, quoted, raw};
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
            e.push_tokens(super::genco_render::indented(
                "        ",
                genco::quote!(conditions = null;),
            ));
        } else {
            e.push_tokens(super::genco_render::indented(
                "        ",
                genco::quote!(conditions = [];),
            ));
            for (kind, value) in &node.conditions {
                e.push_tokens(indented(
                    "        ",
                    quote!(condition = new $(quoted("mx.styles"))::CSSCondition($(quoted(kind)), $(quoted(value)));),
                ));
                e.push_tokens(super::genco_render::indented(
                    "        ",
                    genco::quote!(conditions.push(condition);),
                ));
            }
        }
        e.push_tokens(indented(
            "        ",
            quote!(selector = new $(quoted("mx.styles"))::CSSSelector($(quoted(&node.value)), conditions, selector);),
        ));
    }
}

fn emit_style_factory(e: &mut Emitter, rule: &StyleRule) {
    // `generateIfNullStyleFactory` (:1833-1872) runs only when
    // the declaration has properties (`StyleDeclaration.
    // hasProperties`, any non-empty block); properties emit in
    // source order (independent assignments).
    if rule.blocks.iter().any(|block| !block.props.is_empty()) {
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(if (style.factory == null)),
        ));
        e.push_tokens(super::genco_render::open_brace("        "));
        e.push_tokens(super::genco_render::indented(
            "            ",
            genco::quote!(style.factory = function():void),
        ));
        e.push_tokens(super::genco_render::open_brace("            "));
        for block in &rule.blocks {
            let indent = if block.media.is_some() {
                e.push_tokens(indented(
                    "                ",
                    quote!(if (styleManager.acceptMediaList($(quoted(block.media.as_deref().unwrap_or_default()))))),
                ));
                e.push_tokens(super::genco_render::open_brace("                "));
                "                    "
            } else {
                "                "
            };
            for prop in ash_css::r#gen::source_ordered_props(&block.props) {
                let name = &prop.name;
                let value = &prop.value;
                e.push_tokens(indented(indent, quote!(this.$name = $value;)));
            }
            if block.media.is_some() {
                e.push_tokens(super::genco_render::close_brace("                "));
            }
        }
        e.push_tokens(super::genco_render::punct_line("            ", "};"));
        e.push_tokens(super::genco_render::close_brace("        "));
    }
}

pub(crate) fn emit_style_rules(e: &mut Emitter, style_rules: &[StyleRule]) {
    for rule in style_rules {
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(selector = null;),
        ));
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(conditions = null;),
        ));
        emit_selector_chain(e, &rule.chain);
        let mut comment_line = raw("        // ");
        comment_line.append(rule.selector_text.clone());
        e.push_tokens(comment_line);
        e.push_tokens(indented(
            "        ",
            quote!(style = styleManager.getStyleDeclaration($(quoted(&rule.selector_text)));),
        ));
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(if (!style)),
        ));
        e.push_tokens(super::genco_render::open_brace("        "));
        e.push_tokens(super::genco_render::indented(
            "            ",
            genco::quote!(style = new $(super::genco_render::quoted("mx.styles"))::CSSStyleDeclaration(selector, styleManager);),
        ));
        e.push_tokens(super::genco_render::close_brace("        "));
        emit_style_factory(e, rule);
        // Effect styles (`generateEffectsInitializer` +
        // `generateIfNullEffectsAndPushes`, :1566/:1650-1710).
        if rule.blocks.iter().any(|block| !block.effects.is_empty()) {
            e.push_tokens(super::genco_render::indented(
                "        ",
                genco::quote!(effects = style.mx_internal::effects;),
            ));
            e.push_tokens(super::genco_render::indented(
                "        ",
                genco::quote!(if (!effects)),
            ));
            e.push_tokens(super::genco_render::open_brace("        "));
            e.push_tokens(super::genco_render::indented(
                "            ",
                genco::quote!(effects = style.mx_internal::effects = [];),
            ));
            e.push_tokens(super::genco_render::close_brace("        "));
            for block in &rule.blocks {
                if block.effects.is_empty() {
                    continue;
                }
                let indent = if block.media.is_some() {
                    e.push_tokens(indented(
                        "        ",
                        quote!(if (styleManager.acceptMediaList($(quoted(block.media.as_deref().unwrap_or_default()))))),
                    ));
                    e.push_tokens(super::genco_render::open_brace("        "));
                    "            "
                } else {
                    "        "
                };
                for effect in &block.effects {
                    e.push_tokens(indented(indent, quote!(effects.push($(quoted(effect)));)));
                }
                if block.media.is_some() {
                    e.push_tokens(super::genco_render::close_brace("        "));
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
    style_inits: &[genco_lang_as3::Tokens],
    renderer: bool,
    styles_init: bool,
) {
    emit_module_factory(e, class_name, style_inits, renderer, styles_init);
}

pub(crate) fn emit_module_factory(
    e: &mut Emitter,
    class_name: &str,
    style_inits: &[genco_lang_as3::Tokens],
    renderer: bool,
    styles_init: bool,
) {
    e.push_blank();
    e.push_tokens(super::genco_render::doc_block(&[
        "    /**",
        "     * @private",
        "     **/ ",
    ]));
    e.push_tokens(indented(
        "    ",
        super::genco_render::var_tokens(
            "private",
            "__moduleFactoryInitialized",
            Some("Boolean"),
            Some("false"),
        ),
    ));
    e.push_blank();
    e.push_tokens(super::genco_render::doc_block(&[
        "    /**",
        "     * @private",
        "     * Override the module factory so we can defer setting style declarations",
        "     * until a module factory is set. Without the correct module factory set",
        "     * the style declaration will end up in the wrong style manager.",
        "     **/ ",
    ]));
    e.push_signature_tokens(indented(
        "    ",
        super::genco_render::signature_tokens(
            "override public",
            "set moduleFactory",
            &[("factory", Some("IFlexModuleFactory"))],
            Some("void"),
        ),
    ));
    e.push_tokens(super::genco_render::open_brace("    "));
    e.push_tokens(super::genco_render::indented(
        "        ",
        genco::quote!(super.moduleFactory = factory;),
    ));
    e.push_tokens(super::genco_render::raw("        "));
    e.push_tokens(super::genco_render::indented(
        "        ",
        genco::quote!(if (__moduleFactoryInitialized)),
    ));
    e.push_tokens(super::genco_render::indented(
        "            ",
        genco::quote!(return;),
    ));
    e.push_blank();
    e.push_tokens(super::genco_render::indented(
        "        ",
        genco::quote!(__moduleFactoryInitialized = true;),
    ));
    e.push_blank();
    e.push_blank();
    e.push_tokens(super::genco_render::indented(
        "        ",
        genco_lang_as3::CommentItem::tokens("our style settings"),
    ));
    if style_inits.is_empty() {
        e.push_blank();
        e.push_blank();
    } else {
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco_lang_as3::CommentItem::tokens(" initialize component styles"),
        ));
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(if (!this.styleDeclaration)),
        ));
        e.push_tokens(super::genco_render::open_brace("        "));
        // String-qualified for the plain-`Namespace` kind: Java's
        // `generateStyleDeclarationIfStatement`
        // (`ImplementationGenerator.java:2685-2686`) constructs via
        // `generateResolvedIdentifier` (see `emit_style_rules`).
        e.push_tokens(super::genco_render::indented(
            "            ",
            genco::quote!(this.styleDeclaration = new $(super::genco_render::quoted("mx.styles"))::CSSStyleDeclaration(null, styleManager);),
        ));
        e.push_tokens(super::genco_render::close_brace("        "));
        e.push_blank();
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(this.styleDeclaration.defaultFactory = function():void),
        ));
        e.push_tokens(super::genco_render::open_brace("        "));
        for init in style_inits {
            e.push_tokens(indented("            ", init.clone()));
        }
        e.push_tokens(super::genco_render::punct_line("        ", "};"));
        e.push_blank();
        e.push_blank();
    }
    // `ClassDefLib.vm:145,179`: the ambient call is guarded by the same
    // `styleDefs.size() > 0 || isFlexApplication` condition that emits the
    // function (`ClassDefLib.vm:587`).
    if styles_init && !renderer {
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco_lang_as3::CommentItem::tokens("ambient styles"),
        ));
        let init_fn = format!("_{class_name}_StylesInit");
        e.push_tokens(indented("        ", quote!(mx_internal::$init_fn();)));
    }
    e.push_blank();
    e.push_tokens(super::genco_render::raw("                         "));
    e.push_tokens(super::genco_render::close_brace("    "));
    e.push_tokens(super::genco_render::raw(" "));
}

/// `initialize()` override: Halo roots install the document descriptor
/// first (`describeVisualChildren && isContainer`); Spark roots just
/// chain up. No leading blank: the moduleFactory ` ` line (or the
/// constructor `}` for non-module roots) precedes directly.
pub(crate) fn emit_initialize(e: &mut Emitter, halo: bool) {
    e.push_tokens(super::genco_render::doc_block(&[
        "    /**",
        "     * @private",
        "     **/",
    ]));
    e.push_signature_tokens(indented(
        "    ",
        super::genco_render::signature_tokens("override public", "initialize", &[], Some("void")),
    ));
    e.push_tokens(super::genco_render::open_brace("    "));
    if halo {
        e.push_tokens(super::genco_render::indented(
            "        ",
            genco::quote!(mx_internal::setDocumentDescriptor(_documentDescriptor_);),
        ));
        e.push_blank();
        e.push_blank();
    } else {
        e.push_blank();
        e.push_blank();
    }
    e.push_tokens(super::genco_render::indented(
        "        ",
        genco::quote!(super.initialize();),
    ));
    e.push_tokens(super::genco_render::close_brace("    "));
}

/// One event-handler method: `__id_event` (component) or
/// `___Class_TagN_event` (root), with a col-0 `@private` JSDoc and the
/// verbatim handler body.
pub(crate) fn emit_event_method(e: &mut Emitter, method: &EventMethod) {
    e.push_tokens(super::genco_render::doc_block(&[
        "/**",
        " * @private",
        " **/",
    ]));
    let event_sig = super::genco_render::signature_tokens(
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
    e.embed_signature_tokens(event_sig, mxml_line);
    e.embed_text("{", mxml_line);
    for line in method.body.split('\n') {
        e.embed_tokens(indented("\t", raw(line)), mxml_line);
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
        e.push_tokens(super::genco_render::doc_block(&[
            "    /**",
            "     * @private",
            "     **/",
        ]));
        e.push_tokens(indented(
            "    ",
            super::genco_render::var_tokens(
                "mx_internal",
                fixed_name,
                Some(fixed_ty),
                Some(fixed_init),
            ),
        ));
    }
    e.push_blank();
}
