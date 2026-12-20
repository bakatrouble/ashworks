//! Shared SWC model: mirrors `flex2.compiler.swc.{Versions,
//! SwcFeatures, SwcComponent, SwcScript, SwcDependencySet, SwcLibrary,
//! Digest, SwcFile}` plus the aggregate `SwcCatalog`.

use std::collections::HashMap;

/// `Versions` — `<versions><swc version/><flex version/build/></versions>`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Versions {
    pub lib_version: Option<String>,
    pub flex_version: Option<String>,
    pub flex_build: Option<String>,
    pub minimum_version: Option<String>,
}

/// `SwcFeatures` — `<features>` presence flags.
///
/// One boolean per catalog feature flag, mirroring the five
/// `CatalogReader.FeatureReader` switches in Java; a set or map would
/// obscure the fixed schema.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one bool per fixed catalog feature flag, mirroring Java CatalogReader.FeatureReader"
)]
pub struct SwcFeatures {
    pub debug: bool,
    pub script_deps: bool,
    pub external_deps: bool,
    pub components: bool,
    pub files: bool,
}

/// `SwcComponent` — `<component className name? uri? icon? docs? preview?>`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwcComponent {
    pub class_name: String,
    pub name: Option<String>,
    pub uri: Option<String>,
    pub icon: Option<String>,
    pub docs: Option<String>,
    pub preview: Option<String>,
}

/// Dependency-type codes from `SwcDependencySet`.
pub mod dep_type {
    pub const INHERITANCE: &str = "i";
    pub const NAMESPACE: &str = "n";
    pub const SIGNATURE: &str = "s";
    pub const EXPRESSION: &str = "e";
}

/// One `<dep id type?>` inside a `<script>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwcDependency {
    pub id: String,
    pub dep_type: Option<String>,
}

/// `SwcScript` — `<script name mod signatureChecksum?>` + defs/deps.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwcScript {
    pub name: String,
    pub modtime: i64,
    pub signature_checksum: Option<i64>,
    pub defs: Vec<String>,
    pub deps: Vec<SwcDependency>,
}

/// `Digest` — `<digest type signed value>`; only `SHA-256` is emitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest {
    pub digest_type: String,
    pub signed: bool,
    pub value: String,
}

impl Digest {
    pub const SHA_256: &'static str = "SHA-256";

    /// Map key used by `CatalogReader.createDigestHashValue`
    /// (`hashType + signed`, e.g. `"SHA-256false"`).
    #[must_use]
    pub fn hash_key(&self) -> String {
        crate::digest::create_digest_hash_value(&self.digest_type, self.signed)
    }
}

/// One unknown `<feature-*>` element seen while parsing `catalog.xml`.
///
/// Java's `FeatureReader` ignores unknown features unless they carry
/// `required="true"`, in which case it throws
/// `SwcException.UnsupportedFeature`. The lenient parser keeps them here;
/// [`crate::catalog::parse_catalog_xml_strict`] rejects the required ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownFeature {
    pub name: String,
    pub required: bool,
}

/// The "big 5" default AS3 metadata (`StandardDefs.DefaultAS3Metadata`).
///
/// `CatalogReader.LibraryReader.endElement` backfills these into every
/// library when the catalog version is older than 1.2.
pub const DEFAULT_AS3_METADATA: &[&str] = &[
    "Bindable",
    "Managed",
    "ChangeEvent",
    "NonCommittingChangeEvent",
    "Transient",
];

/// `SwcLibrary` — `<library path>` + scripts/externs/metadata/digests.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwcLibrary {
    pub path: String,
    pub scripts: Vec<SwcScript>,
    pub externs: Vec<String>,
    pub metadata: Vec<String>,
    pub digests: Vec<Digest>,
}

/// `SwcFile` entry — `<file path mod>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwcFileEntry {
    pub path: String,
    pub modtime: i64,
}

/// Whole `catalog.xml` document.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwcCatalog {
    pub versions: Versions,
    pub features: SwcFeatures,
    pub components: HashMap<String, SwcComponent>,
    /// Libraries in catalog.xml document order (slice 29):
    /// insertion order is the order `<library>` elements first
    /// appear in the document, and a repeated `<library path>`
    /// merges into its first slot. Java's `HashMap` iteration
    /// is deterministic-but-hash-ordered; the port consumer
    /// paths that need a canonical order sort explicitly
    /// (`SwcGroup`, context assembly), while the remaining
    /// `values()` consumers (compc catalog closure, included
    /// units) take document order — never process-random
    /// `HashMap` order.
    pub libraries: indexmap::IndexMap<String, SwcLibrary>,
    pub files: HashMap<String, SwcFileEntry>,
    /// Unknown `<feature-*>` elements (see [`UnknownFeature`]).
    pub unknown_features: Vec<UnknownFeature>,
}

impl SwcCatalog {
    /// Total `<script>` count across libraries.
    #[must_use]
    pub fn script_count(&self) -> usize {
        self.libraries.values().map(|l| l.scripts.len()).sum()
    }

    /// Total `<def>` count across libraries.
    #[must_use]
    pub fn def_count(&self) -> usize {
        self.libraries
            .values()
            .flat_map(|l| l.scripts.iter())
            .map(|s| s.defs.len())
            .sum()
    }
}
