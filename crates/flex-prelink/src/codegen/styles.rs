//! The `_<Main>_Styles` source (`StylesContainer.generateStyleSource` port),
//! built as genco-as3 tokens (FLEX-231).

use genco::quote;
use genco_as3::helpers::{
    ArrayItem, ClassItem, ExpressionStatementItem, ForItem, FunctionItem, IfItem,
    ImportDirectiveItem, MetadataItem, PackageItem, Parameter, VariableItem,
};

use super::genco_render::{Tokens, blank_line, line, quoted, raw, render, seq};

/// One `@Embed` asset carried by a `_Styles` unit.
#[derive(Debug, Clone, Default)]
pub struct EmbedAsset {
    /// Mangled property name (`_embed_css_…`).
    pub prop: String,
    /// Embed map attributes (`symbol`, `source`, …).
    pub attrs: Vec<(String, String)>,
    /// Whether this asset declares a font (`fontName` present).
    pub is_font: bool,
}

/// Inputs to [`emit_styles`].
#[derive(Debug, Clone, Default)]
pub struct StylesData {
    pub class_name: String,
    pub embeds: Vec<EmbedAsset>,
    /// Inheriting style names registered in `init` (empty in the driver
    /// today — discovery is a documented gap).
    pub inheriting_styles: Vec<String>,
}

/// The `_<Main>_Styles` source: embed carriers plus the static `init`
/// hook (mirrors `StylesContainer.generateStyleSource` structurally;
/// the filtered per-selector declaration body is a documented gap).
#[must_use]
pub fn emit_styles(data: &StylesData) -> String {
    let mut members = Tokens::new();
    for embed in &data.embeds {
        let args: Vec<Tokens> = embed
            .attrs
            .iter()
            .map(|(key, value)| {
                let mut arg = Tokens::new();
                arg.append(key.clone());
                arg.append("='");
                arg.append(raw(value));
                arg.append("'");
                arg
            })
            .collect();
        line(
            &mut members,
            MetadataItem::tokens(
                "Embed",
                &args,
                &VariableItem::tokens("private static", false, &embed.prop, Some("Class"), None),
            ),
        );
    }
    blank_line(&mut members, init_function(data));
    let class = ClassItem::tokens("public", &data.class_name, None, &[], &members);
    let body = MetadataItem::tokens("ExcludeClass", &[], &class);
    let imports: Vec<ImportDirectiveItem> = [
        "mx.core.IFlexModuleFactory",
        "mx.core.mx_internal",
        "mx.styles.CSSCondition",
        "mx.styles.CSSSelector",
        "mx.styles.CSSStyleDeclaration",
        "mx.styles.IStyleManager2",
    ]
    .iter()
    .map(|name| ImportDirectiveItem::new(name))
    .collect();
    render(&PackageItem::tokens_with_directives("", &imports, &body))
}

/// The static `init` hook (`generateStyleSource` body arm).
fn init_function(data: &StylesData) -> Tokens {
    let impl_name = quoted("mx.styles::IStyleManager2");
    let mut body: Vec<Tokens> = vec![
        VariableItem::tokens(
            "",
            false,
            "styleManager",
            Some("IStyleManager2"),
            Some(&quote!(fbs.getImplementation($impl_name) as IStyleManager2)),
        ),
        VariableItem::tokens("", false, "style", Some("CSSStyleDeclaration"), None),
    ];
    for embed in &data.embeds {
        if embed.is_font {
            let prop = embed.prop.as_str();
            body.push(quote!(Font.registerFont($prop);));
        }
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
    body.push(IfItem::tokens(
        &quote!(styleManager == null),
        &ExpressionStatementItem::tokens(&quote!(style = null)),
        None,
    ));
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
