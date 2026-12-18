//! SWC merge replay (FLEX-235): serial merge of pure harvests
//! in entry order — first-super-wins member tables, locations
//! in entry order, lowest-index error wins.

use flex_sdk_cli::asdoc::swcinput::{LoadedSwc, SwcLoadError, merge_loaded};

fn loaded(name: &str, sup: Option<&str>) -> LoadedSwc {
    let mut tables = flex_swc::LibraryMemberTables::default();
    if let Some(sup) = sup {
        tables.supers.insert("p.C".to_string(), sup.to_string());
    }
    LoadedSwc {
        class_names: vec![name.to_string()],
        tables,
        location: name.to_string(),
    }
}

fn failed(name: &str) -> Result<LoadedSwc, SwcLoadError> {
    Err(SwcLoadError {
        message: format!("unable to load SWC {name}: boom"),
    })
}

#[test]
fn merge_replays_entry_order_first_super_wins() {
    let inputs = merge_loaded(vec![
        Ok(loaded("p.A", Some("p.First"))),
        Ok(loaded("p.B", Some("p.Second"))),
        Ok(loaded("p.C", Some("p.Third"))),
    ])
    .unwrap();
    // Class-name union indexes both dotted and colon forms.
    assert!(inputs.class_names.contains("p.A"));
    assert!(inputs.class_names.contains("p:A"));
    // Locations stay in entry order.
    assert_eq!(inputs.loaded, ["p.A", "p.B", "p.C"]);
    // Member tables merge first-wins per class (`p.C`).
    assert_eq!(
        inputs.member_tables.supers.get("p.C").map(String::as_str),
        Some("p.First")
    );
}

#[test]
fn merge_replays_lowest_index_error() {
    let err = merge_loaded(vec![
        Ok(loaded("p.A", None)),
        failed("bad1.swc"),
        failed("bad2.swc"),
    ])
    .unwrap_err();
    assert_eq!(err.message, "unable to load SWC bad1.swc: boom");
}
