// SPDX-License-Identifier: LGPL-3.0-or-later
//! Conversion context and naming/linkage state (Java
//! `XFLConverter` instance fields: `characterNameMap`,
//! `lastImportedId`, `lastItemIdNumber`, files/datfiles
//! maps, `getSymbolName` :1693-1731, `generateItemId`
//! :6987-6992, `writeLinkage` :2751-2773).

use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use indexmap::IndexSet;

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::xfl::character_library_names::{
    LibraryChar, LibraryCharKind, collect_requested_names, initialize_names,
};
use crate::flash::xfl::export_settings::XflExportSettings;
use crate::flash::xfl::fla_version::FlaVersion;
use crate::flash::xfl::morph_shape_symbols::MorphShapeSymbols;

use super::character::library_kind;

use super::context_usages;

/// Conversion error (Java `IllegalArgumentException` for the AS-version guard).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertError {
    /// FLA version does not support AS1/2.
    FlaVersionNoAs12 {
        /// FLA version short name.
        version: String,
    },
    /// Tween detection quality outside 0..=100.
    TweenQuality(i32),
}

impl core::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::FlaVersionNoAs12 { version } => {
                write!(f, "FLA version {version} does not support AS1/2")
            }
            Self::TweenQuality(quality) => {
                write!(
                    f,
                    "Tween detection quality must be between 0 and 100 ({quality})"
                )
            }
        }
    }
}

impl std::error::Error for ConvertError {}

/// Shared converter state (Java
/// `XFLConverter` fields).
pub struct Converter<'a> {
    /// Source SWF.
    pub swf: &'a Swf,
    /// Export settings.
    pub settings: XflExportSettings,
    /// Target FLA version.
    pub fla_version: FlaVersion,
    /// Library names by character id (Java `characterNameMap`).
    pub names: BTreeMap<i32, String>,
    /// Imported-name counter (Java `lastImportedId`).
    pub imported_counter: i32,
    /// Item-id counter (Java `lastItemIdNumber`).
    pub item_counter: i32,
    /// Library files written under `LIBRARY/`
    /// (Java `files`): media payloads keyed by
    /// symbol file name. Symbol XMLs are
    /// emitted through the flex-xfl package
    /// writer instead.
    pub files: Vec<(String, Vec<u8>)>,
    /// Binary data files written under `bin/`
    /// (Java `datfiles`), keyed by dat file name.
    pub dat_files: Vec<(String, Vec<u8>)>,
    /// Characters exported in the first frame
    /// (Java `charactersExportedInFirstFrame`).
    pub exported_first_frame: HashSet<i32>,
    /// Import linkage URLs by character id
    /// (Java `characterImportLinkageURL`).
    pub import_urls: BTreeMap<i32, String>,
    /// Export-asset variables by character id
    /// (Java `characterVariables`).
    pub variables: BTreeMap<i32, String>,
    /// Single class name by character id
    /// (Java `characterClasses`).
    pub classes: BTreeMap<i32, String>,
    /// Whether any import tag was seen (Java
    /// `hasImport`).
    pub has_import: bool,
    /// Shapes used once without multi-layer
    /// records (Java `nonLibraryShapes`).
    pub non_library_shapes: IndexSet<i32>,
    /// Small shapes (Java `smallShapes`).
    pub small_shapes: HashSet<i32>,
    /// Library folders in authored order (Java
    /// `libraryFolders`).
    pub folders: IndexSet<String>,
    /// Multi-usage morph shape ids (Java `MorphShapeSymbols` set).
    pub morph_multi_usage: HashSet<i32>,
    /// Wrapped morph profiles (Java `MorphShapeSymbols`).
    pub morph_symbols: MorphShapeSymbols,
    /// AS3 matched components (Java `ComponentConverter`).
    pub components: crate::flash::xfl::component_converter::ComponentState,
    /// AS2 matched components (Java `As2ComponentConverter`).
    pub as2_components: crate::flash::xfl::as2_component_converter::As2State,
    /// AS3 initializer analysis outcome (Java
    /// `ComponentConverter` fields `initializers` /
    /// `blockedClasses` / `ignoredMethods`), computed
    /// when AS3 components preselect; consumed by the
    /// component-payload post-pass.
    pub initializer_analysis: Option<crate::flash::xfl::initializer_analysis::InitializerAnalysis>,
    /// Whether the SWF is AS3 (FileAttributes flag).
    pub is_as3: bool,
    /// Cached ABC index for AS3 frame-script
    /// recovery (built lazily on first use).
    pub abc_indexing:
        Option<std::rc::Rc<crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing>>,
    /// Component-instance uniqueID counter (Java convertInstances).
    pub component_instance_counter: u32,
    /// Placed character ids (Java
    /// `placedCharacters` from
    /// `collectPlacedCharacters`).
    pub placed_characters: HashSet<i32>,
    /// Layer outline-color RNG state (Java
    /// `new Random(123)`, XFLConverter.java:284).
    pub outline_seed: u64,
}

/// java.util.Random multiplier (0x5DEECE66D).
const JAVA_RANDOM_MULTIPLIER: u64 = 0x5_DEEC_E66D;

impl<'a> Converter<'a> {
    /// Build context: resolve names (Java
    /// `convertSWF` orchestration preamble,
    /// XFLConverter.java:6024-6300 condensed).
    ///
    /// # Errors
    /// [`ConvertError`] for the tween-quality
    /// range and the min-AS-version guard.
    pub fn new(
        swf: &'a Swf,
        settings: XflExportSettings,
        fla_version: FlaVersion,
    ) -> Result<Self, ConvertError> {
        settings
            .validate_tween_quality()
            .map_err(ConvertError::TweenQuality)?;
        let fa = swf.tags.iter().find_map(|tag| match tag {
            ResolvedTag::FileAttributes(fa) => Some(fa),
            _ => None,
        });
        let use_as3 = fa.is_some_and(|fa| fa.action_script3);
        if !use_as3 && fla_version.min_as_version() > 2 {
            // XFLConverter.java:6073-6075.
            return Err(ConvertError::FlaVersionNoAs12 {
                version: fla_version.short_name().to_string(),
            });
        }
        let mut converter = Self {
            swf,
            settings,
            fla_version,
            names: BTreeMap::new(),
            imported_counter: 0,
            item_counter: 0,
            files: Vec::new(),
            dat_files: Vec::new(),
            exported_first_frame: HashSet::new(),
            import_urls: BTreeMap::new(),
            variables: BTreeMap::new(),
            classes: BTreeMap::new(),
            has_import: false,
            non_library_shapes: IndexSet::new(),
            small_shapes: HashSet::new(),
            folders: IndexSet::new(),
            morph_multi_usage: HashSet::new(),
            morph_symbols: MorphShapeSymbols::default(),
            components: crate::flash::xfl::component_converter::ComponentState::default(),
            as2_components: crate::flash::xfl::as2_component_converter::As2State::default(),
            initializer_analysis: None,
            is_as3: use_as3,
            abc_indexing: None,
            component_instance_counter: 0,
            placed_characters: HashSet::new(),
            outline_seed: (0x7B ^ JAVA_RANDOM_MULTIPLIER) & ((1u64 << 48) - 1),
        };
        converter.collect_characters();
        Ok(converter)
    }

    /// All character ids in the SWF (Java
    /// `getCharactersAndAllDependent` core set;
    /// see module doc of `super` for the
    /// needed-characters walk deviation).
    #[must_use]
    pub fn character_ids(&self) -> Vec<i32> {
        self.swf.character_ids()
    }

    /// Whether an id is a known character.
    #[must_use]
    pub fn has_character(&self, id: i32) -> bool {
        self.swf.get_character(id).is_some()
    }

    fn collect_linkage(&mut self) {
        // Classes: inverse of the SWF class map
        // (Java getCharacterClasses: only when
        // exactly one class name, XFLConverter.java:5511-5521).
        let mut by_id: BTreeMap<i32, Vec<String>> = BTreeMap::new();
        for (class, id) in &self.swf.class_to_character_id {
            by_id.entry(*id).or_default().push(class.clone());
        }
        for (id, mut classes) in by_id {
            classes.sort();
            classes.dedup();
            if classes.len() == 1 {
                self.classes.insert(id, classes.remove(0));
            }
        }
        // Variables + imports + first-frame
        // exports (XFLConverter.java:6190-6260
        // and getCharacterVariables :5524-5547).
        let mut frame = 1;
        for tag in &self.swf.tags {
            context_usages::collect_from_tag(tag, self);
            if frame == 1 {
                match tag {
                    ResolvedTag::ExportAssets(ea) => {
                        for id in &ea.tags {
                            if self.has_character(*id) {
                                self.exported_first_frame.insert(*id);
                            }
                        }
                    }
                    ResolvedTag::SymbolClass(sc) => {
                        for id in &sc.tags {
                            if *id != 0 && self.has_character(*id) {
                                self.exported_first_frame.insert(*id);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if matches!(tag, ResolvedTag::ShowFrame(_)) {
                frame += 1;
            }
        }
        // Class source URLs (Java
        // getClassSourceUrl loop): the port SWF
        // has no class source-url index; skipped
        // (documented deviation).
    }

    fn collect_characters(&mut self) {
        self.collect_linkage();
        // Non-library shapes + small shapes +
        // placed characters + morph usages.
        self.non_library_shapes = context_usages::non_library_shapes(self.swf);
        self.small_shapes = context_usages::small_shapes(self.swf);
        self.placed_characters = context_usages::collect_placed_characters(&self.swf.tags);
        self.morph_multi_usage = context_usages::multi_usage_morph_shapes(&self.swf.tags);
        self.morph_symbols =
            MorphShapeSymbols::collect(self.swf, &self.swf.tags, &self.morph_multi_usage);
        self.collect_components();
        // Names (Java CharacterLibraryNames.initialize
        // + folders from the names).
        let requested = collect_requested_names(&self.swf.tags);
        let characters: Vec<(i32, LibraryCharKind)> = self
            .character_ids()
            .iter()
            .map(|id| {
                let kind = self
                    .swf
                    .get_character(*id)
                    .map_or(LibraryCharKind::Other, library_kind);
                (*id, kind)
            })
            .collect();
        let mut non_library = std::mem::take(&mut self.non_library_shapes);
        self.folders = initialize_names(&requested, &characters, &mut self.names, &mut non_library);
        self.non_library_shapes = non_library;
    }

    /// Library name for a character (Java
    /// `getSymbolName`,
    /// `XFLConverter.java:1693-1731`).
    pub fn symbol_name(&mut self, id: i32, kind: &str) -> String {
        self.symbol_name_full(id, kind, true)
    }

    /// Library name with full-path control
    /// (Java `getSymbolName(..., fullPath)`).
    pub fn symbol_name_full(&mut self, id: i32, kind: &str, full_path: bool) -> String {
        if self.has_character(id) {
            self.names
                .entry(id)
                .or_insert_with(|| format!("{kind} {id}"));
        } else {
            // Imported character without a local
            // definition (Java characterId == -1).
            self.imported_counter += 1;
            let name = if kind == "Font" {
                format!("imported/Imported Font {}", self.imported_counter)
            } else {
                format!("imported/{kind} {}", self.imported_counter)
            };
            self.names.insert(id, name);
        }
        let ret = self.names.get(&id).cloned().unwrap_or_default();
        if ret.contains('/') && !full_path {
            return ret.rsplit('/').next().unwrap_or(&ret).to_string();
        }
        ret
    }

    /// Video library file name (Java
    /// `getVideoName`, `XFLConverter.java:1733-1736`;
    /// folder grouping applies in the media
    /// slice through `names`).
    #[must_use]
    pub fn video_name(&self, id: i32) -> String {
        let default_name = format!("movie{id}");
        let base = self.names.get(&id).cloned().unwrap_or(default_name);
        format!("{base}.flv")
    }

    /// Next item id (Java `generateItemId`,
    /// `XFLConverter.java:6987-6992`: epoch-hex
    /// `-` counter-hex).
    pub fn next_item_id(&mut self) -> String {
        self.item_counter += 1;
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        format!("{epoch:08x}-{:08x}", self.item_counter)
    }

    /// Next dat file name (Java
    /// `"M " + (datfiles.size() + 1) + " " + ts + ".dat"`
    /// in convertMedia/convertSoundMedia).
    #[must_use]
    pub fn dat_file_name(&self, timestamp: i64) -> String {
        format!("M {} {timestamp}.dat", self.dat_files.len() + 1)
    }

    /// Next outline color (Java
    /// `randomOutlineColor`, XFLConverter.java:4439-4448:
    /// java.util.Random(123) nextInt(256) triples
    /// until average >= 128).
    pub fn next_outline_color(&mut self) -> String {
        fn next_int(seed: &mut u64, bound: u64) -> u64 {
            // java.util.Random.next(31) + power-of-two
            // nextInt(bound) fast path (256).
            *seed =
                (seed.wrapping_mul(JAVA_RANDOM_MULTIPLIER).wrapping_add(0xB)) & ((1u64 << 48) - 1);
            let next31 = *seed >> (48 - 31);
            (bound * next31) >> 31
        }
        loop {
            let r = next_int(&mut self.outline_seed, 256);
            let g = next_int(&mut self.outline_seed, 256);
            let b = next_int(&mut self.outline_seed, 256);
            if (r + g + b) / 3 >= 128 {
                return format!("#{r:02X}{g:02X}{b:02X}");
            }
        }
    }

    /// Library char descriptors for naming
    /// (Java `characters` set iteration input).
    #[must_use]
    pub fn library_chars(&self) -> Vec<LibraryChar> {
        self.character_ids()
            .iter()
            .map(|id| LibraryChar {
                id: *id,
                kind: self
                    .swf
                    .get_character(*id)
                    .map_or(LibraryCharKind::Other, library_kind),
            })
            .collect()
    }
}
