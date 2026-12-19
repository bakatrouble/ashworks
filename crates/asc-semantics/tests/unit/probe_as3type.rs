//! Java probe adaptations (as3type slice): `InheritanceEvaluator`
//! (`InheritanceEvaluator.java:65-68,120-208,333-414`) harvests
//! inheritance MultiNames from qualified base/interface names with
//! import-list candidates and removes same-file definitions from
//! the set. The Rust analogue is `Resolver::multi_name_uses`
//! (kind `Inheritance`). The baseless `:Object` synthesis
//! (`:168-171,289-292`) and colon-qualified source bases have no
//! Rust equivalent — recorded in `docs/workflow/probe-adaptation.md`.

use asc_parser::parser::parse;
use asc_semantics::semantics::{DepKind, Resolver};

fn uses(src: &str) -> Vec<asc_semantics::semantics::MultiNameUse> {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.multi_name_uses()
}

fn inheritance(uses: &[asc_semantics::semantics::MultiNameUse], local: &str) -> bool {
    uses.iter()
        .any(|u| u.kind == DepKind::Inheritance && u.local == local)
}

#[test]
fn qualified_base_and_interface_harvest_inheritance_multinames() {
    // Dotted `extends`/`implements` names split at the last separator
    // (`InheritanceEvaluator.getMultiName`, `:393-397`): one candidate
    // namespace (the qualifier), the class/interface local part.
    let got = uses(
        r"package probe {
            public class DeepProbe extends flash.display.Sprite
                implements flash.events.IEventDispatcher {
                public var field:String;
            }
        }",
    );
    let base = got
        .iter()
        .find(|u| u.kind == DepKind::Inheritance && u.local == "Sprite")
        .unwrap_or_else(|| panic!("Sprite inheritance use in {got:?}"));
    assert_eq!(base.namespaces, vec!["flash.display"]);
    let iface = got
        .iter()
        .find(|u| u.kind == DepKind::Inheritance && u.local == "IEventDispatcher")
        .unwrap_or_else(|| panic!("IEventDispatcher inheritance use in {got:?}"));
    assert_eq!(iface.namespaces, vec!["flash.events"]);
}

#[test]
fn same_file_base_is_not_an_inheritance_multiname() {
    // Java removals (`:349-375`): a definition in this compilation
    // unit is stripped from the inheritance set by local-part +
    // namespace match, so `B extends A` (same file) records nothing.
    let got = uses(
        r"package probe {
            public class A {}
            public class B extends A {}
        }",
    );
    assert!(
        !inheritance(&got, "A"),
        "same-file base must not be harvested: {got:?}"
    );
}
