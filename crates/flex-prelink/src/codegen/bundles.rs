//! `_CompiledResourceBundleInfo` / `GeneratedResourceModule`
//! emission (`I18nUtils.codegenCompiledResourceBundleInfo` /
//! `codegenResourceModule` ports), built as genco-as3 tokens
//! (FLEX-231; Java file:line citations at the reference arms).

use std::path::PathBuf;

use genco::quote;
use genco_as3::helpers::{
    ArrayItem, ClassItem, ExpressionStatementItem, ForItem, FunctionItem, IfItem,
    ImportDirectiveItem, MetadataItem, NewItem, PackageItem, ReturnItem, SuperCallItem,
    VariableItem,
};

use super::genco_render::{Tokens, blank_line, quoted, render, seq};
use super::maybe_keep_generated;
use super::{BUNDLE_INFO_CLASS, PreLinkConfig};

/// `_CompiledResourceBundleInfo` (exact port of
/// `I18nUtils.codegenCompiledResourceBundleInfo`).
#[must_use]
pub fn emit_resource_bundle_info(locales: &[String], bundles: &[String]) -> String {
    let names = |values: &[String]| {
        let items: Vec<Tokens> = values.iter().map(|v| quoted(v)).collect();
        ArrayItem::tokens(&items)
    };
    // The `/* of String */` comment tails on the reference getters.
    let getter = |name: &str, values: &[String]| {
        FunctionItem::getter_tokens(
            "public static",
            name,
            Some("Array /* of String */"),
            &ReturnItem::tokens(Some(&names(values))),
        )
    };
    let class = ClassItem::tokens(
        "public",
        BUNDLE_INFO_CLASS,
        None,
        &[],
        &seq(&[
            getter("compiledLocales", locales),
            getter("compiledResourceBundleNames", bundles),
        ]),
    );
    let body = MetadataItem::tokens("ExcludeClass", &[], &class);
    render(&PackageItem::tokens("", &[], &body))
}

/// Inputs to [`emit_resource_module`].
#[derive(Debug, Clone)]
pub struct ResourceModuleData {
    pub class_name: String,
    pub locales: Vec<String>,
    pub bundles: Vec<String>,
}

/// The `GeneratedResourceModule` class for `-include-resource-bundles`
/// (structural port of `I18nUtils.codegenResourceModule`: a `ModuleBase`
/// implementing `IResourceModule` that instantiates each compiled bundle
/// class by name). The Java name carries a temp-file counter
/// (`GeneratedResourceModule123`); ours is deterministic.
#[must_use]
pub fn emit_resource_module(data: &ResourceModuleData) -> String {
    let mut class_names: Vec<Tokens> = Vec::new();
    for bundle in &data.bundles {
        for locale in &data.locales {
            class_names.push(quoted(&format!("{locale}${bundle}_properties")));
        }
    }
    // The reference array literal carries a trailing comma after the
    // last element (`codegenResourceModule`); reproduce token-for-token.
    let mut class_name_array = Tokens::new();
    class_name_array.append("[");
    for item in &class_names {
        class_name_array.append(item);
        class_name_array.append(",");
    }
    class_name_array.append("]");
    let ctor = FunctionItem::tokens(
        "public",
        &data.class_name,
        &[],
        None,
        &ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[])),
    );
    let loop_body = seq(&[
        VariableItem::tokens(
            "",
            false,
            "resourceBundleClass",
            Some("Class"),
            Some(&quote!(Class(getDefinitionByName(
                resourceBundleClassNames[i]
            )))),
        ),
        VariableItem::tokens(
            "",
            false,
            "resourceBundle",
            Some("ResourceBundle"),
            Some(&NewItem::tokens("resourceBundleClass", &[])),
        ),
        ExpressionStatementItem::tokens(&quote!(_resourceBundles.push(resourceBundle))),
    ]);
    let getter_body = seq(&[
        IfItem::tokens(
            &quote!(!_resourceBundles),
            &seq(&[
                ExpressionStatementItem::tokens(&quote!(_resourceBundles = [])),
                VariableItem::tokens(
                    "",
                    false,
                    "n",
                    Some("int"),
                    Some(&quote!(resourceBundleClassNames.length)),
                ),
                ForItem::tokens(
                    &quote!(var i:int = 0),
                    &quote!(i < n),
                    &quote!(i++),
                    &loop_body,
                ),
            ]),
            None,
        ),
        ReturnItem::tokens(Some(&quote!(_resourceBundles))),
    ]);
    let mut members = Tokens::new();
    members.append(VariableItem::tokens(
        "private static",
        false,
        "resourceBundleClassNames",
        Some("Array"),
        Some(&class_name_array),
    ));
    blank_line(&mut members, ctor);
    blank_line(
        &mut members,
        VariableItem::tokens("private", false, "_resourceBundles", Some("Array"), None),
    );
    blank_line(
        &mut members,
        FunctionItem::getter_tokens("public", "resourceBundles", Some("Array"), &getter_body),
    );
    let class = ClassItem::tokens(
        "public",
        &data.class_name,
        Some("ModuleBase"),
        &["IResourceModule"],
        &members,
    );
    // `[ResourceBundle("…")]` per bundle, outermost first
    // (`I18nUtils.codegenResourceModule` metadata lines).
    let mut body = class;
    for bundle in data.bundles.iter().rev() {
        body = MetadataItem::tokens("ResourceBundle", &[quoted(bundle)], &body);
    }
    let directives: Vec<ImportDirectiveItem> = [
        "flash.utils.getDefinitionByName",
        "mx.modules.ModuleBase",
        "mx.resources.IResourceModule",
        "mx.resources.ResourceBundle",
    ]
    .iter()
    .map(|name| ImportDirectiveItem::new(name))
    .collect();
    render(&PackageItem::tokens_with_directives("", &directives, &body))
}

/// Write kept sources when the config asks (mirrors the `keepGenerated…`
/// call sites: FlexInit / loader / bundle-info through `saveGenerated`,
/// styles / watcher straight to the generated directory).
#[must_use]
pub fn keep_generated_sources(
    config: &PreLinkConfig,
    emitted: &[(&str, bool, &str)],
) -> Vec<PathBuf> {
    emitted
        .iter()
        .filter_map(|(name, renamed, code)| maybe_keep_generated(config, name, *renamed, code))
        .collect()
}
