//! The `_<Main>WatcherSetupUtil` class (`WatcherSetupUtil.vm` port),
//! built as genco-as3 tokens (FLEX-231).

use genco::quote;
use genco_as3::helpers::{
    ClassItem, ExpressionStatementItem, FunctionItem, IfItem, ImportDirectiveItem, MetadataItem,
    NewItem, PackageItem, Parameter, ReturnItem, SuperCallItem, VariableItem,
};

mod chains;
mod segments;

use super::genco_render::{Tokens, blank_line, line, quoted, render, seq};
use chains::property_chains_tokens;

/// Inputs to [`emit_watcher_setup_util`].
#[derive(Debug, Clone)]
pub struct WatcherData {
    pub class_name: String,
    pub main_class: String,
    /// Simple property-chain specs for `setup()`: `(binding id,
    /// segments)` pairs in emission order (two-way `fx:Binding`s add a
    /// destination-root chain under their own id); segments encode as
    /// `name@ev1,ev2` (`!` = non-committing) or `[index]`. `None`
    /// emits the skeleton body.
    pub chains: Option<Vec<(usize, Vec<String>)>>,
}

/// The `_<Main>WatcherSetupUtil` class (structural port of
/// `WatcherSetupUtil.vm` output: static `init` binding the util onto the
/// document class, plus `IWatcherSetupUtil2.setup`. With
/// [`WatcherData::chains`] the setup body is the template's
/// `writePropertyWatcher`/`writeWatcherBottom` shape for plain dotted
/// property chains; without them it stays the skeleton (the full
/// per-binding watcher graph is future work owned with the
/// databinding pass).
#[must_use]
pub fn emit_watcher_setup_util(data: &WatcherData) -> String {
    let imports = watcher_imports(data.chains.is_some());

    let main_class = data.main_class.as_str();
    let class_name = data.class_name.as_str();
    let mut members = Tokens::new();
    line(
        &mut members,
        FunctionItem::tokens(
            "public",
            class_name,
            &[],
            None,
            &ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[])),
        ),
    );
    blank_line(
        &mut members,
        FunctionItem::tokens(
            "public static",
            "init",
            &[Parameter {
                name: "fbs",
                ty: Some("IFlexModuleFactory"),
                default: None,
            }],
            Some("void"),
            &seq(&[
                ImportDirectiveItem::tokens(main_class),
                quote!(($main_class).watcherSetupUtil = new $class_name();),
            ]),
        ),
    );
    let setup_body = setup_body_tokens(data, main_class);
    blank_line(
        &mut members,
        FunctionItem::tokens(
            "public",
            "setup",
            &[
                Parameter {
                    name: "target",
                    ty: Some("Object"),
                    default: None,
                },
                Parameter {
                    name: "propertyGetter",
                    ty: Some("Function"),
                    default: None,
                },
                Parameter {
                    name: "staticPropertyGetter",
                    ty: Some("Function"),
                    default: None,
                },
                Parameter {
                    name: "bindings",
                    ty: Some("Array"),
                    default: None,
                },
                Parameter {
                    name: "watchers",
                    ty: Some("Array"),
                    default: None,
                },
            ],
            Some("void"),
            &setup_body,
        ),
    );
    let class = ClassItem::tokens(
        "public",
        class_name,
        None,
        &["mx.binding.IWatcherSetupUtil2"],
        &members,
    );
    let body = MetadataItem::tokens("ExcludeClass", &[], &class);
    render(&PackageItem::tokens_with_directives("", &imports, &body))
}

/// `WatcherSetupUtil.vm` header imports, in template order (the
/// extended watcher imports appear only with chains).
fn watcher_imports(has_chains: bool) -> Vec<ImportDirectiveItem> {
    let mut imports = vec![ImportDirectiveItem::new("mx.core.IFlexModuleFactory")];
    if has_chains {
        imports.push(ImportDirectiveItem::new("mx.binding.ArrayElementWatcher"));
        imports.push(ImportDirectiveItem::new("mx.binding.FunctionReturnWatcher"));
    }
    imports.push(ImportDirectiveItem::new("mx.binding.IWatcherSetupUtil2"));
    if has_chains {
        for name in [
            "mx.binding.PropertyWatcher",
            "mx.binding.RepeaterComponentWatcher",
            "mx.binding.RepeaterItemWatcher",
            "mx.binding.StaticPropertyWatcher",
            "mx.binding.XMLWatcher",
        ] {
            imports.push(ImportDirectiveItem::new(name));
        }
    }
    imports.push(ImportDirectiveItem::new("mx.binding.Watcher"));
    imports
}

/// `setup()` body: template chain emission with chains, the
/// skeleton guard sequence without.
fn setup_body_tokens(data: &WatcherData, main_class: &str) -> Tokens {
    if let Some(chains) = data.chains.as_deref() {
        return property_chains_tokens(chains, main_class);
    }
    seq(&[
        ImportDirectiveItem::tokens("mx.binding.PropertyWatcher"),
        IfItem::tokens(
            &quote!(target == null || watchers == null),
            &ReturnItem::tokens(None),
            None,
        ),
        VariableItem::tokens(
            "",
            false,
            "watcher",
            Some("PropertyWatcher"),
            Some(&NewItem::tokens(
                "PropertyWatcher",
                &[quoted(""), quote!(null)],
            )),
        ),
        ExpressionStatementItem::tokens(&quote!(watchers.push(watcher))),
        IfItem::tokens(
            &quote!(bindings == null || propertyGetter == null),
            &ReturnItem::tokens(None),
            None,
        ),
    ])
}
