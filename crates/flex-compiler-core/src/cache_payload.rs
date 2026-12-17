//! Per-unit cache payload: the persisted post-`generate` unit
//! delta (ABC bytes plus every field a sub-compiler's `generate`
//! may mutate) and its capture/restore. Encoding lives in
//! `cache_codec`; hashing in `cache_hash`; the store in
//! `cache_store`. Format and reuse rules: docs/workflow/incremental.md.

use std::collections::{HashMap, HashSet};

use crate::resolve_state::UnitResolveState;
use crate::{CompilationUnit, GeneratedKind, UnitAsset, UnitEmbed, UnitEmbedClass};

/// The persisted effects of one unit's `generate` (see module docs).
#[derive(Debug, Clone)]
pub(crate) struct UnitPayload {
    pub(crate) bytes: Vec<u8>,
    pub(crate) generated_text: Option<String>,
    pub(crate) diagnostics: Vec<String>,
    pub(crate) context_attrs: Vec<(String, String)>,
    pub(crate) has_asc_context: bool,
    pub(crate) definitions: Vec<String>,
    pub(crate) defined_classes: Vec<(String, String)>,
    pub(crate) dependencies: Vec<String>,
    pub(crate) dependency_kinds: Vec<String>,
    pub(crate) referenced_names: Vec<String>,
    pub(crate) placeholders: Vec<String>,
    pub(crate) interface_first_dep: bool,
    pub(crate) implements_interfaces: Vec<String>,
    pub(crate) implements_entry_ordinal: u64,
    pub(crate) mixins: Vec<String>,
    pub(crate) extra_classes: Vec<String>,
    pub(crate) licensed_class_reqs: Vec<(String, String)>,
    pub(crate) resource_bundle_history: Vec<String>,
    pub(crate) resource_bundles: Vec<String>,
    pub(crate) embeds: Vec<UnitEmbed>,
    pub(crate) embed_classes: Vec<UnitEmbedClass>,
    pub(crate) assets: Vec<UnitAsset>,
    /// Generate-time recorded probes (slice 10; MXML
    /// `deps_refresh` catalog lookups), re-verified on restore.
    pub(crate) probes: Vec<StoredProbe>,
    /// Post-`generate` class census (slice 2 of the key-stability
    /// audit): `generate` records overwrite the parse-time census
    /// with the generated program's census
    /// (`asc_lower/records.rs` apply), and later units' generate
    /// keys read earlier units' censuses through the external-
    /// class fill — a hit must replay that overwrite or every
    /// later key moves. Format v3.
    pub(crate) census: Vec<abc::emitter::ClassCensus>,
}

pub(crate) fn kind_code(kind: GeneratedKind) -> u8 {
    match kind {
        GeneratedKind::None => 0,
        GeneratedKind::FlexInit => 1,
        GeneratedKind::Styles => 2,
        GeneratedKind::BundleInfo => 3,
        GeneratedKind::SystemManagerLoader => 4,
        GeneratedKind::ModuleFactoryLoader => 5,
        GeneratedKind::WatcherSetup => 6,
        GeneratedKind::EmbedAsset => 7,
        GeneratedKind::CssEmbedAsset => 8,
        GeneratedKind::FontEmbedAsset => 9,
        GeneratedKind::OtherGenerated => 10,
        GeneratedKind::FrameworkVersion => 11,
    }
}

pub(crate) fn kind_from_code(code: u8) -> Option<GeneratedKind> {
    Some(match code {
        0 => GeneratedKind::None,
        1 => GeneratedKind::FlexInit,
        2 => GeneratedKind::Styles,
        3 => GeneratedKind::BundleInfo,
        4 => GeneratedKind::SystemManagerLoader,
        5 => GeneratedKind::ModuleFactoryLoader,
        6 => GeneratedKind::WatcherSetup,
        7 => GeneratedKind::EmbedAsset,
        8 => GeneratedKind::CssEmbedAsset,
        9 => GeneratedKind::FontEmbedAsset,
        10 => GeneratedKind::OtherGenerated,
        11 => GeneratedKind::FrameworkVersion,
        _ => return None,
    })
}

impl UnitPayload {
    /// Snapshot `unit` after a successful `generate`; `None` when the
    /// unit carries no bytes (nothing sound to reuse).
    pub(crate) fn capture(unit: &CompilationUnit) -> Option<Self> {
        let mut attrs: Vec<(String, String)> = unit
            .context
            .attributes
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        attrs.sort();
        let mut referenced: Vec<String> = unit.referenced_names.iter().cloned().collect();
        referenced.sort();
        Some(UnitPayload {
            bytes: unit.bytes.clone()?,
            generated_text: unit.generated_text.clone(),
            diagnostics: unit.diagnostics.clone(),
            context_attrs: attrs,
            has_asc_context: unit.context.has_asc_context,
            definitions: unit.definitions.clone(),
            defined_classes: unit.defined_classes.clone(),
            dependencies: unit.dependencies.clone(),
            dependency_kinds: unit.dependency_kinds.clone(),
            referenced_names: referenced,
            placeholders: unit.placeholders.clone(),
            interface_first_dep: unit.interface_first_dep,
            implements_interfaces: unit.implements_interfaces.clone(),
            implements_entry_ordinal: u64::try_from(unit.implements_entry_ordinal).unwrap_or(0),
            mixins: unit.mixins.clone(),
            extra_classes: unit.extra_classes.clone(),
            licensed_class_reqs: unit.licensed_class_reqs.clone(),
            resource_bundle_history: unit.resource_bundle_history.clone(),
            resource_bundles: unit.resource_bundles.clone(),
            embeds: unit.embeds.clone(),
            embed_classes: unit.embed_classes.clone(),
            assets: unit.assets.clone(),
            probes: {
                let mut probes: Vec<StoredProbe> = unit
                    .parse_probes
                    .iter()
                    .map(StoredProbe::from_record)
                    .collect();
                crate::cache_probe::fill_probe_hashes(&mut probes);
                probes
            },
            census: unit.class_census.clone(),
        })
    }

    /// Replay the captured `generate` effects onto a live unit whose
    /// pre-`generate` stages already ran.
    pub(crate) fn restore(&self, unit: &mut CompilationUnit) {
        unit.bytes = Some(self.bytes.clone());
        unit.generated_text.clone_from(&self.generated_text);
        unit.diagnostics.clone_from(&self.diagnostics);
        unit.context.attributes = self
            .context_attrs
            .iter()
            .cloned()
            .collect::<HashMap<_, _>>();
        unit.context.has_asc_context = self.has_asc_context;
        unit.definitions.clone_from(&self.definitions);
        unit.defined_classes.clone_from(&self.defined_classes);
        unit.dependencies.clone_from(&self.dependencies);
        unit.dependency_kinds.clone_from(&self.dependency_kinds);
        unit.referenced_names = self
            .referenced_names
            .iter()
            .cloned()
            .collect::<HashSet<_>>();
        unit.placeholders.clone_from(&self.placeholders);
        unit.interface_first_dep = self.interface_first_dep;
        unit.implements_interfaces
            .clone_from(&self.implements_interfaces);
        unit.implements_entry_ordinal =
            usize::try_from(self.implements_entry_ordinal).unwrap_or(usize::MAX);
        unit.mixins.clone_from(&self.mixins);
        unit.extra_classes.clone_from(&self.extra_classes);
        unit.licensed_class_reqs
            .clone_from(&self.licensed_class_reqs);
        unit.resource_bundle_history
            .clone_from(&self.resource_bundle_history);
        unit.resource_bundles.clone_from(&self.resource_bundles);
        unit.embeds.clone_from(&self.embeds);
        unit.embed_classes.clone_from(&self.embed_classes);
        unit.assets.clone_from(&self.assets);
        unit.parse_probes = self.probes.iter().map(StoredProbe::to_record).collect();
        unit.class_census.clone_from(&self.census);
    }
}

/// Post-`parse1` unit delta plus the post-`parse2` context
/// (slice 4): every field `parse1`/`parse2` may mutate on the
/// unit, captured *before* the driver resolve phases promote
/// MultiNames, so a warm restore replays the resolve phases
/// live exactly as a cold compile does. Fields only later
/// stages fill (external classes, placeholders, file-private
/// ticket, generated text, embed classes) are excluded and
/// rebuild live. No AST/program is stored: adapters re-parse
/// from source text at analyze/generate, so nothing downstream
/// reads a tree from the unit (see `docs/workflow/incremental.md`).
#[derive(Debug, Clone)]
pub(crate) struct ParsedPayload {
    pub(crate) bytes: Option<Vec<u8>>,
    pub(crate) diagnostics: Vec<String>,
    pub(crate) context_attrs: Vec<(String, String)>,
    pub(crate) has_asc_context: bool,
    pub(crate) definitions: Vec<String>,
    pub(crate) defined_classes: Vec<(String, String)>,
    pub(crate) dependencies: Vec<String>,
    pub(crate) dependency_kinds: Vec<String>,
    pub(crate) referenced_names: Vec<String>,
    pub(crate) implements_interfaces: Vec<String>,
    pub(crate) implements_entry_ordinal: u64,
    pub(crate) mixins: Vec<String>,
    pub(crate) extra_classes: Vec<String>,
    pub(crate) licensed_class_reqs: Vec<(String, String)>,
    pub(crate) resource_bundle_history: Vec<String>,
    pub(crate) resource_bundles: Vec<String>,
    pub(crate) embeds: Vec<UnitEmbed>,
    pub(crate) assets: Vec<UnitAsset>,
    pub(crate) census: Vec<abc::emitter::ClassCensus>,
    pub(crate) resolve_state: UnitResolveState,
    /// MXML component-model harvest (`mxml_components`, slice 8):
    /// merged views `parse1` collected into the unit. Empty for
    /// adapters that do not harvest.
    pub(crate) mxml_components: Vec<(String, flex_mxml::r#gen::ComponentInfo)>,
    /// Census snapshot the harvest recorded (`mxml_known_defs`).
    pub(crate) mxml_known_defs: Vec<String>,
    /// Definitions `parse1` itself registered into the symbol
    /// table (slice 8 seeding capture; driver-diffed at
    /// `finish_parse1`), replayed define-if-absent on restore.
    pub(crate) seeded_symbols: Vec<(String, String)>,
    /// Recorded source-path probes (slice 9): re-probed at
    /// restore; any outcome/content drift misses live.
    pub(crate) probes: Vec<StoredProbe>,
    /// Context attributes as of successful `parse2` (filled at
    /// store time; parse2's only unit effect in-tree).
    pub(crate) parse2_context_attrs: Vec<(String, String)>,
    pub(crate) parse2_has_asc_context: bool,
}

/// One recorded probe as stored in the delta (slice 9):
/// outcome code (0 miss, 1 duplicate, 2 hit, 3/4 has-definition
/// true/false, 5/6 has-package true/false — slice 10) + resolved
/// path + content hash (filled at capture for hits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoredProbe {
    pub(crate) qname: String,
    pub(crate) code: u8,
    pub(crate) path: Option<String>,
    pub(crate) content_hash: Option<u64>,
}

impl StoredProbe {
    pub(crate) fn from_record(record: &crate::resolve::ProbeRecord) -> Self {
        let (code, path) = match &record.outcome {
            crate::resolve::ProbeOutcome::Miss => (0, None),
            crate::resolve::ProbeOutcome::Duplicate => (1, None),
            crate::resolve::ProbeOutcome::Hit(found) => {
                (2, Some(found.to_string_lossy().into_owned()))
            }
            crate::resolve::ProbeOutcome::HasDef(true) => (3, None),
            crate::resolve::ProbeOutcome::HasDef(false) => (4, None),
            crate::resolve::ProbeOutcome::HasPkg(true) => (5, None),
            crate::resolve::ProbeOutcome::HasPkg(false) => (6, None),
            crate::resolve::ProbeOutcome::PathExists(found, true) => {
                (7, Some(found.to_string_lossy().into_owned()))
            }
            crate::resolve::ProbeOutcome::PathExists(found, false) => {
                (8, Some(found.to_string_lossy().into_owned()))
            }
        };
        Self {
            qname: record.qname.clone(),
            code,
            path,
            content_hash: None,
        }
    }

    fn to_record(&self) -> crate::resolve::ProbeRecord {
        let outcome = match (self.code, &self.path) {
            (2, Some(path)) => crate::resolve::ProbeOutcome::Hit(std::path::PathBuf::from(path)),
            (1, _) => crate::resolve::ProbeOutcome::Duplicate,
            (3, _) => crate::resolve::ProbeOutcome::HasDef(true),
            (4, _) => crate::resolve::ProbeOutcome::HasDef(false),
            (5, _) => crate::resolve::ProbeOutcome::HasPkg(true),
            (6, _) => crate::resolve::ProbeOutcome::HasPkg(false),
            (7, Some(path)) => {
                crate::resolve::ProbeOutcome::PathExists(std::path::PathBuf::from(path), true)
            }
            (8, Some(path)) => {
                crate::resolve::ProbeOutcome::PathExists(std::path::PathBuf::from(path), false)
            }
            _ => crate::resolve::ProbeOutcome::Miss,
        };
        crate::resolve::ProbeRecord {
            qname: self.qname.clone(),
            outcome,
        }
    }
}

fn sorted_attrs(unit: &CompilationUnit) -> Vec<(String, String)> {
    let mut attrs: Vec<(String, String)> = unit
        .context
        .attributes
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    attrs.sort();
    attrs
}

impl ParsedPayload {
    /// Snapshot `unit` right after a successful `parse1`.
    pub(crate) fn capture(unit: &CompilationUnit) -> Self {
        let mut referenced: Vec<String> = unit.referenced_names.iter().cloned().collect();
        referenced.sort();
        Self {
            bytes: unit.bytes.clone(),
            diagnostics: unit.diagnostics.clone(),
            context_attrs: sorted_attrs(unit),
            has_asc_context: unit.context.has_asc_context,
            definitions: unit.definitions.clone(),
            defined_classes: unit.defined_classes.clone(),
            dependencies: unit.dependencies.clone(),
            dependency_kinds: unit.dependency_kinds.clone(),
            referenced_names: referenced,
            implements_interfaces: unit.implements_interfaces.clone(),
            implements_entry_ordinal: u64::try_from(unit.implements_entry_ordinal)
                .unwrap_or(u64::MAX),
            mixins: unit.mixins.clone(),
            extra_classes: unit.extra_classes.clone(),
            licensed_class_reqs: unit.licensed_class_reqs.clone(),
            resource_bundle_history: unit.resource_bundle_history.clone(),
            resource_bundles: unit.resource_bundles.clone(),
            embeds: unit.embeds.clone(),
            assets: unit.assets.clone(),
            census: unit.class_census.clone(),
            resolve_state: unit.resolve_state.clone(),
            mxml_components: unit.mxml_components.clone(),
            mxml_known_defs: unit.mxml_known_defs.clone(),
            seeded_symbols: Vec::new(),
            probes: unit
                .parse_probes
                .iter()
                .map(StoredProbe::from_record)
                .collect(),
            parse2_context_attrs: Vec::new(),
            parse2_has_asc_context: false,
        }
    }

    /// Fill the parse2-context half from a unit whose `parse2`
    /// just succeeded (called by the store path only).
    pub(crate) fn capture_parse2_context(&mut self, unit: &CompilationUnit) {
        self.parse2_context_attrs = sorted_attrs(unit);
        self.parse2_has_asc_context = unit.context.has_asc_context;
    }

    /// Replay the captured post-`parse1` state onto a fresh unit
    /// whose `parse1` is being skipped.
    pub(crate) fn restore_parse1(&self, unit: &mut CompilationUnit) {
        unit.bytes.clone_from(&self.bytes);
        unit.diagnostics.clone_from(&self.diagnostics);
        unit.context.attributes = self
            .context_attrs
            .iter()
            .cloned()
            .collect::<HashMap<_, _>>();
        unit.context.has_asc_context = self.has_asc_context;
        unit.definitions.clone_from(&self.definitions);
        unit.defined_classes.clone_from(&self.defined_classes);
        unit.dependencies.clone_from(&self.dependencies);
        unit.dependency_kinds.clone_from(&self.dependency_kinds);
        unit.referenced_names = self
            .referenced_names
            .iter()
            .cloned()
            .collect::<HashSet<_>>();
        unit.implements_interfaces
            .clone_from(&self.implements_interfaces);
        unit.implements_entry_ordinal =
            usize::try_from(self.implements_entry_ordinal).unwrap_or(usize::MAX);
        unit.mixins.clone_from(&self.mixins);
        unit.extra_classes.clone_from(&self.extra_classes);
        unit.licensed_class_reqs
            .clone_from(&self.licensed_class_reqs);
        unit.resource_bundle_history
            .clone_from(&self.resource_bundle_history);
        unit.resource_bundles.clone_from(&self.resource_bundles);
        unit.embeds.clone_from(&self.embeds);
        unit.assets.clone_from(&self.assets);
        unit.class_census.clone_from(&self.census);
        unit.resolve_state = self.resolve_state.clone();
        unit.mxml_components.clone_from(&self.mxml_components);
        unit.mxml_known_defs.clone_from(&self.mxml_known_defs);
        unit.parse_probes = self.probes.iter().map(StoredProbe::to_record).collect();
    }

    /// Replay the post-`parse2` context (the only effect the
    /// `parse2` call is being skipped for).
    pub(crate) fn restore_parse2_context(&self, unit: &mut CompilationUnit) {
        unit.context.attributes = self
            .parse2_context_attrs
            .iter()
            .cloned()
            .collect::<HashMap<_, _>>();
        unit.context.has_asc_context = self.parse2_has_asc_context;
    }
}
