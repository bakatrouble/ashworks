//! `FileId`/`UnitId`/`NodeId` newtype tests.

use flex_ids::{FileId, NodeId, UnitId};
use std::collections::HashSet;

#[test]
fn ids_wrap_compare_and_print() {
    assert_eq!(FileId::new(3).get(), 3);
    assert_eq!(UnitId::new(0).get(), 0);
    assert_eq!(NodeId::new(42).get(), 42);
    assert_eq!(FileId::new(3).to_string(), "3");
    assert_eq!(format!("{:?}", UnitId::new(7)), "UnitId(7)");
    assert!(FileId::new(1) < FileId::new(2));
    assert_eq!(FileId::new(5), FileId::new(5));
    assert_ne!(FileId::new(5), FileId::new(6));

    let mut seen = HashSet::new();
    seen.insert(NodeId::new(1));
    seen.insert(NodeId::new(1));
    seen.insert(NodeId::new(2));
    assert_eq!(seen.len(), 2);
}
