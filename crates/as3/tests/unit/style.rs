//! Style fixtures through the public pass entry points.

use crate::fixtures::style;
use crate::helpers::types_of;
use flex_as3::ast::render;
use flex_as3::passes::Extension;
use flex_as3::passes::Level;
use flex_as3::style::StyleExtension;

#[test]
fn fixture_style_registers_type_dep() {
    let mut p = style::styled_button();
    let before = render(&p);
    let types = types_of(&p);
    let mut ext = StyleExtension::new();
    assert!(ext.parse1(&mut p, &types).is_empty());
    // Tree untouched; style registered with colon-form type dep.
    assert_eq!(render(&p), before);
    assert_eq!(ext.registry.styles.len(), 1);
    assert_eq!(ext.registry.styles[0].name, "color");
    assert_eq!(ext.registry.styles[0].type_name.as_deref(), Some("uint"));
    assert!(ext.type_deps.contains(&"uint".to_string()));
    println!(
        "--- before ---\n{before}--- styles ---\n{:?}",
        ext.registry.styles
    );
}

#[test]
fn fixture_style_member_missing_name_conflict() {
    // [Style] on a member is an error.
    let mut p = style::member_style();
    let types = types_of(&p);
    let mut ext = StyleExtension::new();
    let diags = ext.parse1(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    // Missing name= is an error.
    let mut p = style::missing_name();
    let types = types_of(&p);
    let mut ext = StyleExtension::new();
    let diags = ext.parse1(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Error), "{diags:?}");
    // Duplicate style name is a warning, first registration wins.
    let mut p = style::conflicting();
    let types = types_of(&p);
    let mut ext = StyleExtension::new();
    let diags = ext.parse1(&mut p, &types);
    assert!(diags.iter().any(|d| d.level == Level::Warning), "{diags:?}");
    assert_eq!(ext.registry.styles.len(), 1);
    assert_eq!(ext.registry.styles[0].owner, "A");
    println!("{diags:?}");
}

// ---- HostComponent ----
