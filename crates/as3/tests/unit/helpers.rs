//! Shared unit-test helpers (types, bindable runner, extension set).

use flex_as3::ast::{Program, render};
use flex_as3::binding::BindableExtension;
use flex_as3::databinding;
use flex_as3::embed::EmbedExtension;
use flex_as3::host_component::HostComponentExtension;
use flex_as3::managed::ManagedExtension;
use flex_as3::passes::{ClassInfo, Extension, Level};
use flex_as3::signature::SignatureExtension;
use flex_as3::skin_part::SkinPartExtension;
use flex_as3::style::StyleExtension;
use std::collections::HashMap;

pub(crate) fn types_of(program: &Program) -> HashMap<String, ClassInfo> {
    program
        .classes
        .iter()
        .map(|c| (c.name.clone(), ClassInfo::default()))
        .collect()
}

pub(crate) fn run_bindable(program: &mut Program) -> String {
    let types = types_of(program);
    let before = render(program);
    let mut ext = BindableExtension::new();
    let d1 = ext.parse1(program, &types);
    assert!(d1.iter().all(|d| d.level != Level::Error), "{d1:?}");
    let d2 = ext.parse2(program, &types);
    assert!(d2.iter().all(|d| d.level != Level::Error), "{d2:?}");
    format!("--- before ---\n{before}--- after ---\n{}", render(program))
}

pub(crate) fn new_extensions() -> Vec<Box<dyn Extension>> {
    vec![
        Box::new(SignatureExtension::default()),
        Box::new(EmbedExtension::new()),
        Box::new(StyleExtension::new()),
        Box::new(HostComponentExtension::default()),
        Box::new(SkinPartExtension::new()),
        Box::new(BindableExtension::new()),
        Box::new(databinding::DataBindingExtension::new()),
        Box::new(ManagedExtension::new()),
    ]
}
