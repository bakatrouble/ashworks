//! Generated-batch injection (split from `prelink`).

use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{PreLink, Source, SourcePath, mime};

use super::prelink::unit_for;

/// Run generated-batch injection for an AS module root whose
/// `ModuleBase` dependency carries `kind`; returns the `run`
/// verdict and the (possibly extended) sources.
fn run_module_base(kind: &str, class_text: &str) -> (bool, Vec<Source>) {
    let mut sources = vec![Source::inline("MyModule.as", mime::AS, class_text)];
    let mut unit = unit_for("MyModule.as", "as", "", false);
    unit.defs
        .add_top_level(flex_ids::QName::parse_any("MyModule"));
    unit.deps.list = vec![flex_resolve::Dependency::new(
        flex_ids::QName::parse_any("mx.modules.ModuleBase"),
        flex_ids::DepKinds::from_codes(kind),
    )];
    let mut units = vec![unit];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    let ran = pre.run(&mut sources, &mut units);
    (ran, sources)
}

#[test]
fn generated_batch_as_module_base_gets_factory_only_with_inheritance_kind() {
    // AS root with an `i`-kind ModuleBase dep: factory loader only
    // (no Styles/FlexInit), named `<Window>_mx_core_FlexModuleFactory`.
    let (ran, sources) = run_module_base(
        "i",
        "package { public class MyModule extends ModuleBase {} }",
    );
    assert!(ran);
    let names: Vec<&str> = sources[1..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["MyModule_mx_core_FlexModuleFactory.as"]);
    let code = sources[1].load_text().expect("factory text");
    assert!(code.contains("extends mx.core.FlexModuleFactory"), "{code}");
    assert!(code.contains("mainClassName: \"MyModule\""), "{code}");
    assert!(!code.contains("mixins:"), "{code}");

    // A bare expression-kind reference is not a loader-aware base:
    // nothing is injected.
    let (ran, sources) = run_module_base("e", "package { public class MyModule {} }");
    assert!(!ran);
    assert_eq!(sources.len(), 1);
}

#[test]
fn run_injects_generated_sources_once() {
    let mut sources = vec![Source::inline("App.mxml", mime::MXML, "<s:Application/>")];
    let mut units = vec![unit_for("App.mxml", "mxml", "Application", false)];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    assert_eq!(
        sources.len(),
        4,
        "{:?}",
        sources.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    // Second round: nothing new (idempotent, no driver spin).
    assert!(!pre.run(&mut sources, &mut units));
    assert_eq!(sources.len(), 4);
}
