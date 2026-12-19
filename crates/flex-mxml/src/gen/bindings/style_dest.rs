//! Style-destination bindings: classification and the
//! `setStyle` destination closure (split from `mod.rs` for the
//! 400-line cap).

use genco::quote;

use super::super::Emitter;
use super::super::genco_render::{indented, quoted};
use super::super::model::ComponentInfo;

/// Whether a binding destination is a style destination (Java
/// `BindingExpression.isStyle()`, `destinationStyle != null`,
/// `flex2/compiler/mxml/rep/BindingExpression.java:696-699`):
/// `DeclarationHandler.invoke` resolves the attribute event-first,
/// then property, then effect, then style
/// (`flex2/compiler/mxml/lang/DeclarationHandler.java:81-129`), and
/// `processEffectText`/`processStyleText` record effect/style
/// binding destinations via `setDestinationStyle`
/// (`flex2/compiler/mxml/builder/AbstractBuilder.java:665,721`).
/// Properties (and events) are never style destinations.
pub(super) fn binding_dest_is_style(name: &str, info: Option<&ComponentInfo>) -> bool {
    match info {
        Some(info) => {
            !info.properties.contains_key(name)
                && !info.events.contains(name)
                && (info.effects.contains(name) || info.styles.contains_key(name))
        }
        // Without a type table `type.getStyle(name)` /
        // `type.getEffect(name)` cannot resolve, so no destination
        // is a style destination (`DeclarationHandler.java:108-112`
        // emits a style only on a successful lookup).
        None => false,
    }
}

/// Destination-function argument for one attribute binding: the
/// `root.setStyle(style, _sourceFunctionReturnValue)` closure for
/// style destinations (`ImplementationGenerator.java:1513-1519`),
/// else the simple-chain `null` (`:600-604`).
pub(super) fn emit_binding_dest(
    e: &mut Emitter,
    style_dest: Option<&(String, String)>,
    dest_ty: &str,
) {
    match style_dest {
        Some((root, name)) => {
            e.push_tokens(indented(
                "            ",
                quote!(function(_sourceFunctionReturnValue:$dest_ty):void),
            ));
            e.push_tokens(super::super::genco_render::open_brace("            "));
            e.push_tokens(indented(
                "                ",
                quote!($root.setStyle($(quoted(name)), _sourceFunctionReturnValue);),
            ));
            e.push_tokens(super::super::genco_render::punct_line("            ", "},"));
        }
        None => e.push_tokens(super::super::genco_render::indented(
            "            ",
            genco::quote!(null,),
        )),
    }
}
