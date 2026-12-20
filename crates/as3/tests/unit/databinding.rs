//! DataBinding watcher plans through the public pass entry points.

use crate::fixtures::databinding::fixture_bindings;
use crate::helpers::types_of;
use flex_as3::ast::render;
use flex_as3::databinding;
use flex_as3::passes::Extension;

#[test]
fn fixture_databinding_watcher_chains() {
    let p = fixture_bindings();
    let before = render(&p);
    let (plans, diags) = databinding::first_pass(&p);
    assert!(diags.is_empty());
    assert_eq!(plans.len(), 2);
    assert_eq!(
        plans[0].steps,
        vec![
            databinding::WatcherStep::Property("user".into()),
            databinding::WatcherStep::Property("addresses".into()),
            databinding::WatcherStep::ArrayElement("[0]".into()),
            databinding::WatcherStep::Property("city".into()),
        ]
    );
    assert_eq!(
        plans[1].steps,
        vec![databinding::WatcherStep::FunctionReturn("total".into())]
    );
    let setup = databinding::second_pass("Doc", &plans);
    assert_eq!(setup.class_name, "Doc_watcherSetupUtil");
    assert_eq!(setup.watcher_count, 5);
    assert!(
        setup.lines.iter().any(|l| l.contains("addChild")),
        "parent linkage emitted"
    );
    println!(
        "--- before ---\n{before}--- setup ---\n{}",
        setup.lines.join("\n")
    );
}

#[test]
fn fixture_databinding_generate_materializes_setup_class() {
    let mut p = fixture_bindings();
    let before = render(&p);
    let types = types_of(&p);
    let mut ext = databinding::DataBindingExtension::new();
    let diags = ext.generate(&mut p, &types);
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(ext.setups.len(), 1);
    assert!(
        p.classes.iter().any(|c| c.name == "Doc_watcherSetupUtil"),
        "{before}"
    );
    println!("--- before ---\n{before}--- after ---\n{}", render(&p));
}

// ---- Signature ----
