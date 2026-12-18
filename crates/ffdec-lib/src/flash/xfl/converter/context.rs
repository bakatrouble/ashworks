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
use crate::flash::xfl::character_library_names::{LibraryChar, LibraryCharKind};
use crate::flash::xfl::export_settings::XflExportSettings;
use crate::flash::xfl::fla_version::FlaVersion;
use crate::flash::xfl::morph_shape_symbols::MorphShapeSymbols;

use super::character::library_kind;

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
    pub initializer_analysis:
        Option<std::sync::Arc<crate::flash::xfl::initializer_analysis::InitializerAnalysis>>,
    /// Whether the SWF is AS3 (FileAttributes flag).
    pub is_as3: bool,
    /// Component-instance uniqueID counter (Java convertInstances).
    pub component_instance_counter: u32,
    /// Placed character ids (Java
    /// `placedCharacters` from
    /// `collectPlacedCharacters`).
    pub placed_characters: HashSet<i32>,
    /// Layer outline-color RNG state (Java
    /// `new Random(123)`, XFLConverter.java:284).
    pub outline_seed: u64,
    /// Worker-sentinel mode for the parallel `convert_symbols`
    /// pool (FLEX-261 slice A): when `Some`, `next_outline_color`
    /// emits per-symbol sentinel colors instead of advancing the
    /// shared RNG; the deterministic merge assigns real colors
    /// in character order. `None` on the real converter.
    pub color_sentinel: Option<u32>,
    /// Worker-sentinel mode for `next_item_id` (same scheme).
    pub item_sentinel: Option<u32>,
    /// Worker-sentinel mode for component-instance uniqueIDs.
    pub uid_sentinel: Option<u32>,
    /// Worker-mode imported-name encounters `(character id,
    /// kind)` in call order; the merge assigns the real
    /// imported numbering in character order.
    pub imported_events: Vec<(i32, String)>,
    /// Worker-mode default-name insertions `(character id,
    /// name)` in call order (the `or_insert` default branch
    /// of `symbol_name_full`); the merge replays them into
    /// the real names map in order.
    pub names_inserted: Vec<(i32, String)>,
    /// Shared pool for per-depth scene conversion
    /// (FLEX-261 slice A step 2), built lazily from
    /// `settings.threads` on first scene conversion.
    pub scene_pool: Option<std::sync::Arc<rayon::ThreadPool>>,
    /// Progress sink (FLEX-270); `None` = silent.
    /// Cloned into pool workers by `worker_clone`
    /// (the sink itself is the shared atomic state).
    pub progress: Option<std::sync::Arc<dyn crate::flash::xfl::progress::XflProgressSink>>,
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
            component_instance_counter: 0,
            placed_characters: HashSet::new(),
            outline_seed: (0x7B ^ JAVA_RANDOM_MULTIPLIER) & ((1u64 << 48) - 1),
            color_sentinel: None,
            item_sentinel: None,
            uid_sentinel: None,
            imported_events: Vec::new(),
            names_inserted: Vec::new(),
            scene_pool: None,
            progress: None,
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
            if !self.names.contains_key(&id) {
                let name = format!("{kind} {id}");
                if self.color_sentinel.is_some() {
                    self.names_inserted.push((id, name.clone()));
                }
                self.names.insert(id, name);
            }
        } else if self.color_sentinel.is_some() {
            // Worker mode (parallel symbol conversion): record
            // the encounter; the merge assigns the real imported
            // numbering in character order and rewrites the
            // sentinel token in the produced output.
            let seq = self.imported_events.len();
            self.imported_events.push((id, kind.to_string()));
            self.names.insert(id, format!("\u{1}imp{seq}\u{2}"));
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
        if let Some(seq) = &mut self.item_sentinel {
            let n = *seq;
            *seq += 1;
            return format!("itemWS{n}");
        }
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
        if let Some(seq) = &mut self.color_sentinel {
            let n = *seq;
            *seq += 1;
            return format!("#WS{n}");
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

    /// Shared per-depth scene pool, built once
    /// from `settings.threads` (FLEX-271: worker
    /// clones must share this pool — rebuilding it
    /// per symbol clone meant a fresh pool (and
    /// thread set) per converted symbol).
    pub fn scene_pool_shared(&mut self) -> std::sync::Arc<rayon::ThreadPool> {
        self.scene_pool
            .get_or_insert_with(|| {
                std::sync::Arc::new(
                    crate::flash::abc::types::method_body::batch::build_decompile_pool(
                        self.settings.threads,
                    ),
                )
            })
            .clone()
    }

    /// Report entering a phase (no-op without a sink).
    pub fn progress_phase(&self, phase: crate::flash::xfl::progress::XflPhase) {
        if let Some(sink) = &self.progress {
            sink.phase(phase);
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
