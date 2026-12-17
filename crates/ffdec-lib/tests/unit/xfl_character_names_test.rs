// SPDX-License-Identifier: LGPL-3.0-or-later
//! CharacterLibraryNames tests (moved from
//! the src module test block; layout rule:
//! no `#[cfg(test)]` under src/).

use std::collections::{BTreeMap, HashSet};

use ffdec_lib::flash::xfl::character_library_names::{
    CharacterLibraryNames, GroupFolder, GroupKindTags, LibraryCharKind, initialize_names, safe_path,
};
use indexmap::IndexSet;

#[test]
fn safe_path_matches_java_rules() {
    // CharacterLibraryNames.java:138-153.
    assert_eq!(safe_path("a/b"), "a/b");
    assert_eq!(safe_path("a\\b"), "a/b");
    assert_eq!(safe_path("a<b>c"), "a_b_c");
    assert_eq!(safe_path("CON"), "_CON");
    assert_eq!(safe_path("com1.txt"), "_com1.txt");
    assert_eq!(safe_path("name..."), "name_");
    assert_eq!(safe_path("/x/"), "x");
    assert_eq!(safe_path(""), "");
}

#[test]
fn initialize_assigns_requested_and_defaults() {
    // CharacterLibraryNames.java:92-126.
    let requested = BTreeMap::from([(5, "My Clip".to_string()), (7, "My Clip".to_string())]);
    let characters = vec![
        (5, LibraryCharKind::Other),
        (6, LibraryCharKind::Image),
        (7, LibraryCharKind::Other),
    ];
    let mut names = BTreeMap::new();
    let mut non_library = IndexSet::from([5, 6]);
    let folders = initialize_names(&requested, &characters, &mut names, &mut non_library);
    assert_eq!(names.get(&5).map(String::as_str), Some("My Clip"));
    assert_eq!(names.get(&7).map(String::as_str), Some("My Clip 2"));
    assert_eq!(names.get(&6), None);
    assert!(!non_library.contains(&5));
    assert!(folders.is_empty());
}

#[test]
fn grouping_folders_by_kind() {
    // CharacterLibraryNames.java:66-89.
    let mut names = BTreeMap::from([
        (1, "Symbol 1".to_string()),
        (2, "Symbol 2".to_string()),
        (3, "fold/Symbol 3".to_string()),
    ]);
    let mut grouping = CharacterLibraryNames::new(IndexSet::new(), &names);
    grouping.group_characters(
        &[
            (1, GroupKindTags::Sprite),
            (2, GroupKindTags::Image),
            (3, GroupKindTags::Sprite),
        ],
        &mut names,
        &[],
        &HashSet::new(),
    );
    assert_eq!(
        names.get(&1).map(String::as_str),
        Some("Movie Clips/Symbol 1")
    );
    // Java keeps the existing name as basename;
    // the kind default only applies when the
    // character has no name yet
    // (CharacterLibraryNames.java:89).
    assert_eq!(names.get(&2).map(String::as_str), Some("Bitmaps/Symbol 2"));
    assert_eq!(names.get(&3).map(String::as_str), Some("fold/Symbol 3"));
    let (folder, basename) = CharacterLibraryNames::group_folder(
        GroupKindTags::Image,
        2,
        None,
        &HashSet::new(),
        &HashSet::new(),
    )
    .expect("image groups");
    assert_eq!(folder, GroupFolder::Bitmaps);
    assert_eq!(basename, "Bitmap 2");
}
