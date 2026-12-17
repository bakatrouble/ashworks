// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.tags.TagTypeInfo`
//! (TagTypeInfo.java:24-55) plus the
//! `Tag.getKnownClasses` registry table
//! (Tag.java:322-441: `addTagInfo` order,
//! id/name from each tag class's `ID`/`NAME`
//! constants, version range from its
//! `@SWFVersion` annotation, defaults
//! from=1/to=Integer.MAX_VALUE per
//! SWFVersion.java:33-35). Rows are
//! `(id, name, from_version, to_version)`.

/// Known tag class info (Java `TagTypeInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagTypeInfo {
    /// Tag id (Java `id`).
    pub id: i32,
    /// Tag class name (Java `name`).
    pub name: &'static str,
    /// First SWF version (Java `@SWFVersion`
    /// `from`, default 1).
    pub from_version: i32,
    /// Last SWF version (Java `@SWFVersion`
    /// `to`, default `Integer.MAX_VALUE`).
    pub to_version: i32,
}

impl From<(i32, &'static str, i32, i32)> for TagTypeInfo {
    fn from(row: (i32, &'static str, i32, i32)) -> Self {
        Self {
            id: row.0,
            name: row.1,
            from_version: row.2,
            to_version: row.3,
        }
    }
}

/// Known tag class rows in Java `addTagInfo`
/// order (Tag.java:328-420).
pub const KNOWN_TAG_CLASS_ROWS: &[(i32, &str, i32, i32)] = &[
    (74, "CSMSettings", 8, i32::MAX),
    (63, "DebugID", 6, i32::MAX),
    (87, "DefineBinaryData", 9, i32::MAX),
    (21, "DefineBitsJPEG2", 2, i32::MAX),
    (35, "DefineBitsJPEG3", 3, i32::MAX),
    (90, "DefineBitsJPEG4", 10, i32::MAX),
    (36, "DefineBitsLossless2", 3, i32::MAX),
    (20, "DefineBitsLossless", 2, i32::MAX),
    (6, "DefineBits", 1, i32::MAX),
    (34, "DefineButton2", 3, i32::MAX),
    (23, "DefineButtonCxform", 2, i32::MAX),
    (17, "DefineButtonSound", 2, i32::MAX),
    (7, "DefineButton", 1, i32::MAX),
    (37, "DefineEditText", 4, i32::MAX),
    (48, "DefineFont2", 3, i32::MAX),
    (75, "DefineFont3", 8, i32::MAX),
    (91, "DefineFont4", 10, i32::MAX),
    (73, "DefineFontAlignZones", 8, i32::MAX),
    (62, "DefineFontInfo2", 6, i32::MAX),
    (13, "DefineFontInfo", 1, i32::MAX),
    (88, "DefineFontName", 9, i32::MAX),
    (10, "DefineFont", 1, i32::MAX),
    (84, "DefineMorphShape2", 8, i32::MAX),
    (46, "DefineMorphShape", 3, i32::MAX),
    (78, "DefineScalingGrid", 8, i32::MAX),
    (86, "DefineSceneAndFrameLabelData", 9, i32::MAX),
    (22, "DefineShape2", 2, i32::MAX),
    (32, "DefineShape3", 3, i32::MAX),
    (83, "DefineShape4", 8, i32::MAX),
    (2, "DefineShape", 1, i32::MAX),
    (14, "DefineSound", 1, i32::MAX),
    (39, "DefineSprite", 3, i32::MAX),
    (33, "DefineText2", 3, i32::MAX),
    (11, "DefineText", 1, i32::MAX),
    (60, "DefineVideoStream", 6, i32::MAX),
    (82, "DoABC2", 9, i32::MAX),
    (72, "DoABC", 9, i32::MAX),
    (12, "DoAction", 1, i32::MAX),
    (59, "DoInitAction", 6, i32::MAX),
    (64, "EnableDebugger2", 6, i32::MAX),
    (58, "EnableDebugger", 5, 5),
    (93, "EnableTelemetry", 17, i32::MAX),
    (0, "End", 1, i32::MAX),
    (56, "ExportAssets", 5, i32::MAX),
    (69, "FileAttributes", 8, i32::MAX),
    (43, "FrameLabel", 3, i32::MAX),
    (71, "ImportAssets2", 8, i32::MAX),
    (57, "ImportAssets", 5, 7),
    (8, "JPEGTables", 1, i32::MAX),
    (77, "Metadata", 1, i32::MAX),
    (26, "PlaceObject2", 3, i32::MAX),
    (70, "PlaceObject3", 8, i32::MAX),
    (94, "PlaceObject4", 19, i32::MAX),
    (4, "PlaceObject", 1, i32::MAX),
    (85, "PlaceImagePrivate", 9, i32::MAX),
    (41, "ProductInfo", 7, i32::MAX),
    (24, "Protect", 2, i32::MAX),
    (28, "RemoveObject2", 3, i32::MAX),
    (5, "RemoveObject", 1, i32::MAX),
    (65, "ScriptLimits", 7, i32::MAX),
    (9, "SetBackgroundColor", 1, i32::MAX),
    (66, "SetTabIndex", 7, i32::MAX),
    (1, "ShowFrame", 1, i32::MAX),
    (19, "SoundStreamBlock", 1, i32::MAX),
    (45, "SoundStreamHead2", 3, i32::MAX),
    (18, "SoundStreamHead", 1, i32::MAX),
    (89, "StartSound2", 9, i32::MAX),
    (15, "StartSound", 1, i32::MAX),
    (76, "SymbolClass", 9, i32::MAX),
    (61, "VideoFrame", 6, i32::MAX),
    (1005, "DefineCompactedFont", 1, i32::MAX),
    (1003, "DefineExternalGradient", 1, i32::MAX),
    (1001, "DefineExternalImage", 1, i32::MAX),
    (1009, "DefineExternalImage2", 1, i32::MAX),
    (1006, "DefineExternalSound", 1, i32::MAX),
    (1007, "DefineExternalStreamSound", 1, i32::MAX),
    (1004, "DefineGradientMap", 1, i32::MAX),
    (1008, "DefineSubImage", 1, i32::MAX),
    (1000, "ExporterInfo", 1, i32::MAX),
    (1002, "FontTextureInfo", 1, i32::MAX),
    (513, "IggyExternalImage", 1, i32::MAX),
    (38, "DefineVideo", 3, i32::MAX),
    (49, "GenCommand", 3, i32::MAX),
    (52, "FontRef", 3, i32::MAX),
    (42, "DefineTextFormat", 3, i32::MAX),
    (40, "NameCharacter", 3, i32::MAX),
    (51, "CharacterSet", 3, i32::MAX),
    (41, "SerialNumber", 1, 6),
    (3, "FreeCharacter", 1, i32::MAX),
    (29, "SyncFrame", 3, i32::MAX),
];

/// Known class by name (Java
/// `getKnownClassesByName`, Tag.java:433-441:
/// name map filled with the same entries).
#[must_use]
pub fn known_tag_class_by_name(name: &str) -> Option<TagTypeInfo> {
    KNOWN_TAG_CLASS_ROWS
        .iter()
        .find(|row| row.1 == name)
        .map(|row| TagTypeInfo::from(*row))
}

/// Tag class name for `id` at `swf_version`
/// (Java `TagStub.getNameProperties` selection,
/// TagStub.java:81-96: first entry, refined by
/// the first version-range match when several
/// classes share the id).
#[must_use]
pub fn known_tag_class_name(id: i32, swf_version: i32) -> Option<&'static str> {
    let candidates: Vec<&(i32, &str, i32, i32)> = KNOWN_TAG_CLASS_ROWS
        .iter()
        .filter(|row| row.0 == id)
        .collect();
    let first = candidates.first()?;
    let mut selected = *first;
    // Java iterates the whole list only when it
    // holds more than one entry; the first
    // version-range match wins, else the first
    // entry stands (upstream quirk).
    if candidates.len() > 1 {
        for row in &candidates {
            if swf_version >= row.2 && swf_version <= row.3 {
                selected = row;
                break;
            }
        }
    }
    Some(selected.1)
}
