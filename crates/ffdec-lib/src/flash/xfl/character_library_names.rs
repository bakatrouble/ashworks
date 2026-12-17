// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `CharacterLibraryNames.java`
//! (`flash/xfl/CharacterLibraryNames.java:44-174`):
//! restores Library names from `NameCharacter`
//! tags and optionally groups items by type.
//!
//! Deviation: Java keys maps by tag identity;
//! the port keys by character id (the port's
//! `Swf` character index key). Character kinds
//! are supplied by the caller as
//! [`LibraryCharKind`] instead of `instanceof`
//! checks over tag classes.

use std::collections::{BTreeMap, HashSet};

use indexmap::IndexSet;

use crate::flash::tags::resolved_tag::ResolvedTag;

/// Character kind for naming/grouping (Java
/// `instanceof` dispatch in
/// `CharacterLibraryNames.java:62-89,99-107`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryCharKind {
    /// `ImageTag` (`Bitmap` default,
    /// `CharacterLibraryNames.java:100`).
    Image,
    /// `SoundTag` (`Sound` default,
    /// `CharacterLibraryNames.java:101`).
    Sound,
    /// `FontTag` (`Font` default,
    /// `CharacterLibraryNames.java:102`).
    Font,
    /// Any other character (`Symbol` default).
    Other,
}

/// One character taking part in naming (Java
/// `CharacterTag` identity + id).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryChar {
    /// Character id (Java `getCharacterId()`).
    pub id: i32,
    /// Naming kind.
    pub kind: LibraryCharKind,
}

/// Grouping folder for a character (Java
/// `groupCharacters`,
/// `CharacterLibraryNames.java:62-89`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupFolder {
    /// `Movie Clips` (sprites).
    MovieClips,
    /// `Buttons`.
    Buttons,
    /// `Graphics` (library shapes / morphs).
    Graphics,
    /// `Fonts`.
    Fonts,
    /// `Videos`.
    Videos,
    /// `Sounds`.
    Sounds,
    /// `Bitmaps`.
    Bitmaps,
}

impl GroupFolder {
    /// Folder name as authored (Java string
    /// literals, `CharacterLibraryNames.java:66-88`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::MovieClips => "Movie Clips",
            Self::Buttons => "Buttons",
            Self::Graphics => "Graphics",
            Self::Fonts => "Fonts",
            Self::Videos => "Videos",
            Self::Sounds => "Sounds",
            Self::Bitmaps => "Bitmaps",
        }
    }
}

/// Case-insensitive uniqueness (Java
/// `uniqueName`, `CharacterLibraryNames.java:130-136`).
fn unique_name(used: &mut HashSet<String>, base: &str) -> String {
    let mut name = base.to_string();
    let mut suffix = 2;
    while !used.insert(name.to_lowercase()) {
        name = format!("{base} {suffix}");
        suffix += 1;
    }
    name
}

/// Folder path part before the first slash
/// chain (helper for `initialize` folder set,
/// `CharacterLibraryNames.java:120-125`).
fn folders_of(names: &BTreeMap<i32, String>) -> IndexSet<String> {
    let mut folders = IndexSet::new();
    for name in names.values() {
        let mut slash = name.find('/');
        while let Some(at) = slash {
            folders.insert(name[..at].to_string());
            slash = name[at + 1..].find('/').map(|next| at + 1 + next);
        }
    }
    folders
}

/// Make a requested name a safe library path
/// (Java `safePath`,
/// `CharacterLibraryNames.java:138-153`:
/// `\` -> `/`, control/`<>:"|?*` -> `_`,
/// trailing dots/spaces -> `_`, Windows
/// reserved device names prefixed `_`).
#[must_use]
pub fn safe_path(name: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in name.replace('\\', "/").split('/') {
        let replaced: String = part
            .chars()
            .map(|c| {
                if (c as u32) < 0x20 || "<>:\"|?*".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        // Java replaces the whole trailing run
        // with a single `_` ([. ]+$).
        let trimmed = replaced.trim_end_matches(['.', ' ']);
        let mut cleaned = trimmed.to_string();
        if trimmed.len() < replaced.len() {
            cleaned.push('_');
        }
        if cleaned.is_empty() {
            continue;
        }
        if is_reserved_device_name(&cleaned) {
            cleaned = format!("_{cleaned}");
        }
        parts.push(cleaned);
    }
    parts.join("/")
}

fn is_reserved_device_name(part: &str) -> bool {
    // Java: (?i)(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\..*)?
    // (CharacterLibraryNames.java:146).
    let stem = part.split('.').next().unwrap_or(part);
    let upper = stem.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit()
            && upper.as_bytes()[3] != b'0')
}

/// Collect requested names from tags (Java
/// `collect`, `CharacterLibraryNames.java:155-167`):
/// `NameCharacter` tags, recursing into sprite
/// sub-tags; later entries win.
#[must_use]
pub fn collect_requested_names(tags: &[ResolvedTag]) -> BTreeMap<i32, String> {
    let mut requested = BTreeMap::new();
    collect_into(tags, &mut requested);
    requested
}

fn collect_into(tags: &[ResolvedTag], requested: &mut BTreeMap<i32, String>) {
    for tag in tags {
        match tag {
            ResolvedTag::NameCharacter(named) if !named.name.is_empty() => {
                requested.insert(named.character_id, named.name.clone());
            }
            ResolvedTag::DefineSprite(sprite) => {
                collect_into(&sprite.sub_tags, requested);
            }
            _ => {}
        }
    }
}

/// Restore names from requested `NameCharacter`
/// names (Java `initialize`,
/// `CharacterLibraryNames.java:92-126`): fills
/// `names` for characters with a requested
/// name that are in `characters`, removes them
/// from `non_library_shapes` (a named shape
/// belongs in the Library), and returns the
/// folder set derived from all names.
pub fn initialize_names(
    requested: &BTreeMap<i32, String>,
    characters: &[(i32, LibraryCharKind)],
    names: &mut BTreeMap<i32, String>,
    non_library_shapes: &mut IndexSet<i32>,
) -> IndexSet<String> {
    let mut requested: BTreeMap<i32, String> = requested
        .iter()
        .map(|(id, name)| (*id, safe_path(name)))
        .filter(|(_, name)| !name.is_empty())
        .collect();
    let character_set: HashSet<i32> = characters.iter().map(|(id, _)| *id).collect();
    let mut used: HashSet<String> = HashSet::new();
    for (id, kind) in characters {
        if !requested.contains_key(id) {
            let kind_name = match kind {
                LibraryCharKind::Image => "Bitmap",
                LibraryCharKind::Sound => "Sound",
                LibraryCharKind::Font => "Font",
                LibraryCharKind::Other => "Symbol",
            };
            used.insert(
                names
                    .entry(*id)
                    .or_insert_with(|| format!("{kind_name} {id}"))
                    .to_lowercase(),
            );
        }
    }
    // Java iterates the LinkedHashMap in
    // insertion order; the port recomputes a
    // deterministic id order (documented
    // deviation: map iteration order is not
    // observable beyond suffix assignment when
    // requested names collide case-insensitively).
    let mut ordered: Vec<i32> = requested.keys().copied().collect();
    ordered.sort_unstable();
    for id in ordered {
        if !character_set.contains(&id) {
            continue;
        }
        let value = requested.remove(&id).unwrap_or_default();
        let unique = unique_name(&mut used, &value);
        names.insert(id, unique);
        non_library_shapes.shift_remove(&id);
    }
    folders_of(names)
}

/// Library grouping state (Java
/// `CharacterLibraryNames` instance fields +
/// `inFolder`, `CharacterLibraryNames.java:46-60`).
#[derive(Debug)]
pub struct CharacterLibraryNames {
    folders: IndexSet<String>,
    used: HashSet<String>,
    folder_names: BTreeMap<String, String>,
}

impl CharacterLibraryNames {
    /// New grouping over existing folders and
    /// names (Java ctor,
    /// `CharacterLibraryNames.java:50-60`).
    #[must_use]
    pub fn new(folders: IndexSet<String>, names: &BTreeMap<i32, String>) -> Self {
        let mut used: HashSet<String> = folders.iter().map(|f| f.to_lowercase()).collect();
        for name in names.values() {
            if name.contains('/') {
                used.insert(name.to_lowercase());
            }
        }
        let folder_names = folders
            .iter()
            .map(|f| (f.to_lowercase(), f.clone()))
            .collect();
        Self {
            folders,
            used,
            folder_names,
        }
    }

    /// Unique name inside a folder (Java
    /// `inFolder`, `CharacterLibraryNames.java:62-65`).
    pub fn in_folder(&mut self, folder: &str, basename: &str) -> String {
        let folder_name = self
            .folder_names
            .entry(folder.to_lowercase())
            .or_insert_with(|| folder.to_string())
            .clone();
        self.folders.insert(folder_name.clone());
        unique_name(&mut self.used, &format!("{folder_name}/{basename}"))
    }

    /// Folders seen so far (Java `folders`).
    #[must_use]
    pub fn folders(&self) -> &IndexSet<String> {
        &self.folders
    }

    /// Folder + default name for a character
    /// (Java `groupCharacters` dispatch,
    /// `CharacterLibraryNames.java:66-89`).
    /// Returns `None` to skip (Java `continue`).
    #[must_use]
    pub fn group_folder(
        kind_tags: GroupKindTags,
        id: i32,
        current_name: Option<&str>,
        inline_shapes: &HashSet<i32>,
        morph_shape_ids: &HashSet<i32>,
    ) -> Option<(GroupFolder, String)> {
        if current_name.is_some_and(|name| name.contains('/')) {
            return None;
        }
        let mut default_name = format!("Symbol {id}");
        let folder = match kind_tags {
            GroupKindTags::Sprite => GroupFolder::MovieClips,
            GroupKindTags::Button => GroupFolder::Buttons,
            GroupKindTags::Shape if !inline_shapes.contains(&id) => GroupFolder::Graphics,
            GroupKindTags::MorphShape if morph_shape_ids.contains(&id) => GroupFolder::Graphics,
            GroupKindTags::Font { glyph_count } if glyph_count > 0 => {
                default_name = format!("Font {id}");
                GroupFolder::Fonts
            }
            GroupKindTags::VideoStream => {
                default_name = format!("movie{id}");
                GroupFolder::Videos
            }
            GroupKindTags::Sound => {
                default_name = format!("Sound {id}");
                GroupFolder::Sounds
            }
            GroupKindTags::Image => {
                default_name = format!("Bitmap {id}");
                GroupFolder::Bitmaps
            }
            _ => return None,
        };
        Some((folder, current_name.map_or(default_name, str::to_string)))
    }

    /// Group every character lacking a folder
    /// in its name (Java `groupCharacters`,
    /// `CharacterLibraryNames.java:67-90`).
    pub fn group_characters(
        &mut self,
        characters: &[(i32, GroupKindTags)],
        names: &mut BTreeMap<i32, String>,
        non_library_shapes: &[i32],
        morph_shape_ids: &HashSet<i32>,
    ) {
        let inline_shapes: HashSet<i32> = non_library_shapes.iter().copied().collect();
        for (id, kind_tags) in characters {
            let current = names.get(id).map(String::as_str);
            if let Some((folder, basename)) =
                Self::group_folder(*kind_tags, *id, current, &inline_shapes, morph_shape_ids)
            {
                let grouped = self.in_folder(folder.name(), &basename);
                names.insert(*id, grouped);
            }
        }
    }
}

/// Tag-kind dispatch for grouping (Java
/// `instanceof` chain,
/// `CharacterLibraryNames.java:66-88`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKindTags {
    /// `DefineSpriteTag`.
    Sprite,
    /// `ButtonTag` (DefineButton/DefineButton2).
    Button,
    /// `ShapeTag` (DefineShape family).
    Shape,
    /// `MorphShapeTag`.
    MorphShape,
    /// `FontTag` with glyph count.
    Font {
        /// Glyph count (Java `getCharacterCount()`).
        glyph_count: usize,
    },
    /// `DefineVideoStreamTag`.
    VideoStream,
    /// `DefineSoundTag`.
    Sound,
    /// `ImageTag` (bitmap family).
    Image,
    /// Anything else (skipped).
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(names.get(&6).map(String::as_str), Some("Bitmap 6"));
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
}
