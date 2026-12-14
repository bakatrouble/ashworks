//! Generated-batch injection (split from `prelink`).

use flex_compiler_core::{DependencyPreLink, PreLink, Source, SourcePath, mime};

use super::prelink::unit_for;

#[test]
fn generated_batch_as_module_base_gets_factory() {
    // AS root with an `i`-kind ModuleBase dep: factory loader only
    // (no Styles/FlexInit), named `<Window>_mx_core_FlexModuleFactory`.
    let mut sources = vec![Source::inline(
        "MyModule.as",
        mime::AS,
        "package { public class MyModule extends ModuleBase {} }",
    )];
    let mut unit = unit_for("MyModule.as", "as", "", false);
    unit.definitions = vec!["MyModule".into()];
    unit.dependencies = vec!["mx.modules.ModuleBase".into()];
    unit.dependency_kinds = vec!["i".into()];
    let mut units = vec![unit];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(pre.run(&mut sources, &mut units));
    let names: Vec<&str> = sources[1..].iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["MyModule_mx_core_FlexModuleFactory.as"]);
    let code = sources[1].load_text().expect("factory text");
    assert!(code.contains("extends mx.core.FlexModuleFactory"), "{code}");
    assert!(code.contains("mainClassName: \"MyModule\""), "{code}");
    assert!(!code.contains("mixins:"), "{code}");
}

#[test]
fn generated_batch_as_module_base_needs_inheritance_kind() {
    // A bare expression-kind reference is not a loader-aware base.
    let mut sources = vec![Source::inline(
        "MyModule.as",
        mime::AS,
        "package { public class MyModule {} }",
    )];
    let mut unit = unit_for("MyModule.as", "as", "", false);
    unit.definitions = vec!["MyModule".into()];
    unit.dependencies = vec!["mx.modules.ModuleBase".into()];
    unit.dependency_kinds = vec!["e".into()];
    let mut units = vec![unit];
    let mut pre = DependencyPreLink::new(SourcePath::default());
    assert!(!pre.run(&mut sources, &mut units));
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
