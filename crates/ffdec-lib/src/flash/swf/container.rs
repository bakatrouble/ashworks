// SPDX-License-Identifier: LGPL-3.0-or-later
//! The `Swf` container model (see `super`
//! module doc for the split).

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::{ScriptPack, script_packs};
use crate::flash::swf_compression::SwfCompression;
use crate::flash::swf_header::SwfHeader;
use crate::flash::swf_open_exception::SwfOpenException;
use crate::flash::tags::resolve_tag::ResolvedTag;
use crate::flash::types::rect::Rect;

use super::characters::collect_characters;
use super::decompress::decompress;
use super::save::check_invalid_sprites_in;
use super::tag_list::{SwfTagList, parse_tag_list};
use super::tag_resolve::resolve_tags_and_hash;

/// SWF container (Java `SWF` core fields; Java
/// public fields port as `pub` fields).
#[derive(Debug)]
pub struct Swf {
    /// SWF version (Java `version`).
    pub version: i32,
    /// Uncompressed file size (Java `fileSize`).
    pub file_size: i64,
    /// Compression mode (Java `compression`).
    pub compression: SwfCompression,
    /// GFX profile flag (Java `gfx`).
    pub gfx: bool,
    /// Harman encryption flag (Java `encrypted`).
    pub encrypted: bool,
    /// LZMA properties (Java `lzmaProperties`).
    pub lzma_properties: Option<Vec<u8>>,
    /// Display rect (Java `displayRect`).
    pub display_rect: Rect,
    /// Frame rate (Java `frameRate`).
    pub frame_rate: f32,
    /// Frame count (Java `frameCount`).
    pub frame_count: i32,
    /// Resolved tags, trailing End removed (Java
    /// `tags` + `hasEndTag` handling).
    pub tags: Vec<ResolvedTag>,
    /// Whether a trailing End tag was present
    /// (Java `hasEndTag`, default true).
    pub has_end_tag: bool,
    /// Normalized uncompressed bytes (Java
    /// `uncompressedData`).
    pub uncompressed_data: Arc<[u8]>,
    /// Character index: character id -> index path
    /// into `tags`/`sub_tags` (Java `characters`
    /// map; first definition wins, duplicates are
    /// logged and skipped upstream).
    characters: HashMap<i32, Vec<usize>>,
    /// SHA-256 hex of the uncompressed data (Java
    /// `hashSha256`, SWF.java:708; refreshed on save).
    pub hash_sha256: String,
    /// Export name -> character id (Java
    /// `exportNameToCharacter`, populated by
    /// `assignExportNamesToSymbols`).
    pub(crate) export_name_to_character: HashMap<String, i32>,
    /// Class name -> character id (Java
    /// `classToCharacterId`, populated by
    /// `assignClassesToSymbols`).
    pub(crate) class_to_character_id: HashMap<String, i32>,
    /// Obfuscated-name replacements in insertion
    /// order (Java `obfuscatedIdentifiersMap`
    /// LinkedHashMap; see `obfuscated_identifiers`
    /// module).
    pub(crate) obfuscated_identifiers: std::sync::RwLock<Vec<(String, String)>>,
    /// Lazily computed cyclic sprite character ids
    /// (FLEX-271: `build_timeline` runs per symbol on
    /// the conversion pool, so the whole-SWF cyclic
    /// scan must be computed once per `Swf`, not per
    /// timeline build). Computed from `tags` on first
    /// use; the converter treats a loaded `Swf` as
    /// immutable afterwards.
    pub(crate) cyclic_characters_once: std::sync::OnceLock<std::collections::HashSet<i32>>,
}

impl Swf {
    /// Parses a (possibly compressed) SWF from
    /// bytes (Java `SWF(InputStream, ...)`
    /// constructor sequence with
    /// `allowUncompressed=true`).
    pub fn from_bytes(data: &[u8]) -> Result<Self, SwfOpenException> {
        Self::from_bytes_with_threads(data, 0)
    }

    /// Parses a (possibly compressed) SWF from
    /// bytes with an explicit tag-resolution
    /// worker count (`0`: available parallelism
    /// all available cores; `1`: sequential — see
    /// `super::tag_resolve`).
    pub fn from_bytes_with_threads(data: &[u8], threads: usize) -> Result<Self, SwfOpenException> {
        let (header, bytes) = decompress(data, true)?;
        let backing: Arc<[u8]> = Arc::from(bytes);
        let list = parse_tag_list(&backing)?;
        Ok(Self::build(header, &list, backing, threads))
    }

    /// Parses already-decompressed SWF bytes
    /// (Java constructor tail after `decompress`).
    pub fn from_uncompressed(data: Arc<[u8]>) -> Result<Self, SwfOpenException> {
        Self::from_uncompressed_with_threads(data, 0)
    }

    /// Parses already-decompressed SWF bytes
    /// with an explicit tag-resolution worker
    /// count (see [`Self::from_bytes_with_threads`]).
    pub fn from_uncompressed_with_threads(
        data: Arc<[u8]>,
        threads: usize,
    ) -> Result<Self, SwfOpenException> {
        let list = parse_tag_list(&data)?;
        let header = list.header.clone();
        Ok(Self::build(header, &list, data, threads))
    }

    fn build(header: SwfHeader, list: &SwfTagList, data: Arc<[u8]>, threads: usize) -> Self {
        let (mut tags, hash_sha256) =
            resolve_tags_and_hash(&list.tags, header.gfx, header.version, threads, &data);
        // Java constructor order (SWF.java:2515):
        // checkInvalidSprites, characters,
        // export/class assignment. Hashing already
        // overlapped resolution on the parallel
        // path (see `tag_resolve` module doc).
        check_invalid_sprites_in(&mut tags);
        let mut characters: HashMap<i32, Vec<usize>> = HashMap::new();
        collect_characters(&tags, &mut Vec::new(), &mut characters);
        let mut swf = Self {
            version: header.version,
            file_size: header.file_size,
            compression: header.compression,
            gfx: header.gfx,
            encrypted: header.encrypted,
            lzma_properties: header.lzma_properties,
            display_rect: list.display_rect,
            frame_rate: list.frame_rate,
            frame_count: list.frame_count,
            tags,
            has_end_tag: list.has_end_tag,
            uncompressed_data: data,
            characters,
            hash_sha256,
            export_name_to_character: HashMap::new(),
            class_to_character_id: HashMap::new(),
            obfuscated_identifiers: std::sync::RwLock::new(Vec::new()),
            cyclic_characters_once: std::sync::OnceLock::new(),
        };
        swf.assign_export_names_to_symbols();
        swf.assign_classes_to_symbols();
        swf
    }

    /// Character by id (Java `getCharacters().get(id)`;
    /// `None` when absent).
    #[must_use]
    pub fn get_character(&self, character_id: i32) -> Option<&ResolvedTag> {
        let path = self.characters.get(&character_id)?;
        let mut list: &[ResolvedTag] = &self.tags;
        let mut current: Option<&ResolvedTag> = None;
        for (depth, index) in path.iter().enumerate() {
            let tag = list.get(*index)?;
            if depth + 1 == path.len() {
                current = Some(tag);
            } else if let ResolvedTag::DefineSprite(sprite) = tag {
                list = &sprite.sub_tags;
            } else {
                return None;
            }
        }
        current
    }

    /// Sorted character ids present in the index
    /// (Java map keys; sorted here for determinism).
    #[must_use]
    pub fn character_ids(&self) -> Vec<i32> {
        let mut ids: Vec<i32> = self.characters.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Character by class name (Java
    /// `getCharacterByClass`): symbol-class /
    /// export-assets name to character id.
    #[must_use]
    pub fn get_character_by_class(&self, class_name: &str) -> Option<&ResolvedTag> {
        fn find_id(tags: &[ResolvedTag], class_name: &str, out: &mut Option<i32>) {
            for tag in tags {
                match tag {
                    ResolvedTag::SymbolClass(symbol) => {
                        for (name, id) in symbol.names.iter().zip(&symbol.tags) {
                            if name == class_name {
                                *out = Some(*id);
                                return;
                            }
                        }
                    }
                    ResolvedTag::ExportAssets(export) => {
                        for (name, id) in export.names.iter().zip(&export.tags) {
                            if name == class_name {
                                *out = Some(*id);
                                return;
                            }
                        }
                    }
                    ResolvedTag::DefineSprite(sprite) => {
                        find_id(&sprite.sub_tags, class_name, out);
                        if out.is_some() {
                            return;
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut mapped_id: Option<i32> = None;
        find_id(&self.tags, class_name, &mut mapped_id);
        mapped_id.and_then(|id| self.get_character(id))
    }

    /// Top-level tags with the given tag id (Java
    /// `getTagData(tagId)` over the tag list).
    #[must_use]
    pub fn tags_by_id(&self, tag_id: i32) -> Vec<&ResolvedTag> {
        self.tags
            .iter()
            .filter(|tag| tag.tag().id == tag_id)
            .collect()
    }

    /// AS3 document class name (Java
    /// `getDocumentClass`: the SymbolClass name for
    /// character id 0, top-level tags only).
    #[must_use]
    pub fn get_document_class(&self) -> Option<String> {
        for tag in &self.tags {
            if let ResolvedTag::SymbolClass(symbol) = tag {
                for (name, id) in symbol.names.iter().zip(&symbol.tags) {
                    if *id == 0 {
                        return Some(name.clone());
                    }
                }
            }
        }
        None
    }

    /// ABCs of the top-level `ABCContainerTag`s
    /// (Java `getAbcList`).
    #[must_use]
    pub fn abc_list(&self) -> Vec<Rc<abc::structured::Abc>> {
        let mut result = Vec::new();
        for tag in &self.tags {
            let abc = match tag {
                ResolvedTag::DoAbc(tag) => tag.abc.as_ref(),
                ResolvedTag::DoAbc2(tag) => tag.abc.as_ref(),
                _ => None,
            };
            if let Some(abc) = abc {
                result.push(Rc::new(abc.clone()));
            }
        }
        result
    }

    /// ABC index over this SWF's ABCs (Java
    /// `getAbcIndex` core).
    ///
    /// Documented deviation: Java parents the index
    /// on the player-global ABC index
    /// (`SWF.initPlayer()`); the port SWF reader
    /// loads no playerglobal, so the parent is
    /// `None` and the index covers only this SWF's
    /// ABCs. Rebuilt per call (Java caches).
    #[must_use]
    pub fn abc_index(&self) -> AbcIndexing {
        let abcs = self.abc_list();
        AbcIndexing::with_abcs(None, &abcs)
    }

    /// Whether this is an AS3 SWF (Java `isAS3`,
    /// SWF.java:1595-1598): the FileAttributes
    /// `actionScript3` flag, else (flag tag absent)
    /// whether any ABC tag is present.
    #[must_use]
    pub fn is_as3(&self) -> bool {
        for tag in &self.tags {
            if let ResolvedTag::FileAttributes(attrs) = tag {
                return attrs.action_script3;
            }
        }
        !self.abc_list().is_empty()
    }

    /// All AS3 script packs (Java `getAS3Packs`,
    /// SWF.java:3351-3365: every ABC's script packs;
    /// the duplicate-path warning is a Java log line
    /// with no port counterpart).
    #[must_use]
    pub fn get_as3_packs(&self) -> Vec<ScriptPack> {
        let mut packs = Vec::new();
        for abc in self.abc_list() {
            for script_index in 0..abc.scripts.len() {
                let script_index = i32::try_from(script_index).unwrap_or(i32::MAX);
                packs.extend(script_packs(&abc, script_index, None));
            }
        }
        packs
    }

    /// Script packs by class name (Java
    /// `getScriptPacksByClassNames` plain-name form:
    /// pack class path = `package.script`).
    ///
    /// Documented deviation: Java's `**`/`.*`
    /// wildcard forms of `findScriptPacksByPath` are
    /// not ported (no in-tree caller uses them; the
    /// shipped definition data carries one plain
    /// `variantClass`).
    #[must_use]
    pub fn get_script_packs_by_class_names(&self, class_names: &[&str]) -> Vec<ScriptPack> {
        let mut result = Vec::new();
        for abc in self.abc_list() {
            for script_index in 0..abc.scripts.len() {
                let script_index = i32::try_from(script_index).unwrap_or(i32::MAX);
                for pack in script_packs(&abc, script_index, None) {
                    let path = if pack.package_name.is_empty() {
                        pack.script_name.clone()
                    } else {
                        format!("{}.{}", pack.package_name, pack.script_name)
                    };
                    if class_names.contains(&path.as_str()) {
                        result.push(pack);
                    }
                }
            }
        }
        result
    }
}
