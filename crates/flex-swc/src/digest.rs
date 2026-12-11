//! Digest computation/verification and RSL wiring — port of
//! `flex2.compiler.swc.Digest` (+ `CatalogReader.createDigestHashValue`)
//! and the `runtime-shared-library-path` half of
//! `flex2.compiler.common.Configuration` (`RslPathInfo`, `getRslPathInfo`,
//! `getRslExcludedLibraries`, `static-link-runtime-shared-libraries`).
//!
//! Java semantics reproduced here:
//!
//! * [`compute_sha256_hex`] — `Digest.computeDigest`: SHA-256 over the raw
//!   bytes, rendered as lowercase hex with one zero-pad per byte
//!   (`Integer.toHexString`, i.e. `{:02x}` per byte).
//! * [`verify_digest`] — recompute over the `library.swf` entry bytes and
//!   compare against the catalog's unsigned `SHA-256` digest value.
//! * [`RslEntry`] — one `-runtime-shared-library-path` argument group:
//!   the SWC to link against (logically added to `-external-library-path`),
//!   plus ordered `(rsl-url, policy-file-url)` pairs. A `.swz` URL marks a
//!   signed RSL (`RslPathInfo.SIGNED_RSL_URL_DOT_EXTENSION`).
//! * [`RslConfig`] — the full `-runtime-shared-library-path` list plus the
//!   `-static-link-runtime-shared-libraries` override. With static linking,
//!   RSL SWCs link their code in and contribute no excluded libraries
//!   (`Configuration.getRslExcludedLibraries` returns empty).

use sha2::{Digest as _, Sha256};

/// Map key used by `CatalogReader.createDigestHashValue`
/// (`hashType + signed`, e.g. `"SHA-256false"`).
#[must_use]
pub fn create_digest_hash_value(hash_type: &str, signed: bool) -> String {
    format!("{hash_type}{signed}")
}

/// Compute the SHA-256 hex digest of `bytes`, Java-compatibly
/// (lowercase, two hex digits per byte).
#[must_use]
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let out = hasher.finalize();
    let mut s = String::with_capacity(out.len() * 2);
    for b in out {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Outcome of checking a catalog digest against recomputed bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigestVerdict {
    /// Recomputed value equals the catalog value.
    Match,
    /// Values differ (bytes changed after the SWC was built, or the digest
    /// covers different bytes than the bare entry).
    Mismatch,
    /// No digest of that type/signedness is recorded in the catalog.
    Absent,
}

/// Look up the `(digest_type, signed)` digest recorded for `library_path`
/// and compare it against `SHA-256(library_bytes)`.
///
/// Mirrors what `Digest.computeDigest` enables at load time; the Java
/// compiler itself only *reads* digests from the catalog and lets the
/// linker/tools compare them.
#[must_use]
pub fn verify_library_digest(
    catalog: &crate::types::SwcCatalog,
    library_path: &str,
    library_bytes: &[u8],
    signed: bool,
) -> DigestVerdict {
    let key = create_digest_hash_value(crate::types::Digest::SHA_256, signed);
    let Some(lib) = catalog.libraries.get(library_path) else {
        return DigestVerdict::Absent;
    };
    let Some(recorded) = lib.digests.iter().find(|d| d.hash_key() == key) else {
        return DigestVerdict::Absent;
    };
    if compute_sha256_hex(library_bytes) == recorded.value {
        DigestVerdict::Match
    } else {
        DigestVerdict::Mismatch
    }
}

/// `true` when an RSL URL targets a signed RSL (`.swz` extension).
/// Mirrors `RslPathInfo.isRslUrlSigned`.
#[must_use]
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "mirrors Java RslPathInfo.isRslUrlSigned plain endsWith (query strings included); Path::extension would accept uppercase, which Java rejects"
)]
pub fn is_signed_rsl_url(url: &str) -> bool {
    url.ends_with(".swz")
}

/// One `-runtime-shared-library-path` argument group.
/// Mirrors `Configuration.RslPathInfo`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RslEntry {
    /// SWC path as given on the command line / config file.
    pub swc_path: String,
    /// Ordered `(rsl-url, policy-file-url)` pairs; failovers follow the
    /// primary pair. Policy URLs may be empty strings (Java pads a missing
    /// trailing policy URL with `""` so the lists stay aligned).
    pub url_pairs: Vec<(String, String)>,
}

impl RslEntry {
    pub fn new(swc_path: impl Into<String>) -> Self {
        RslEntry {
            swc_path: swc_path.into(),
            url_pairs: Vec::new(),
        }
    }

    /// Add one `(rsl-url, policy-file-url)` pair.
    /// Mirrors `addRslUrl` + `addPolicyFileUrl`.
    pub fn add_pair(&mut self, rsl_url: &str, policy_file_url: &str) {
        self.url_pairs
            .push((rsl_url.to_string(), policy_file_url.to_string()));
    }

    /// RSL URLs in load order (primary first, failovers after).
    #[must_use]
    pub fn rsl_urls(&self) -> Vec<&str> {
        self.url_pairs.iter().map(|(u, _)| u.as_str()).collect()
    }

    /// Policy-file URL aligned with each RSL URL.
    #[must_use]
    pub fn policy_file_urls(&self) -> Vec<&str> {
        self.url_pairs.iter().map(|(_, p)| p.as_str()).collect()
    }

    /// Per-URL signed flags, aligned with [`RslEntry::rsl_urls`].
    /// Mirrors `getSignedFlags`.
    #[must_use]
    pub fn signed_flags(&self) -> Vec<bool> {
        self.url_pairs
            .iter()
            .map(|(u, _)| is_signed_rsl_url(u))
            .collect()
    }

    /// Parse one `-runtime-shared-library-path` value: the first element is
    /// the SWC, the rest alternate `rsl-url policy-file-url …`. A missing
    /// trailing policy URL is padded with `""`, exactly like
    /// `Configuration.cfgRuntimeSharedLibraryPath`.
    ///
    /// Returns `None` when fewer than 2 elements are given (Java throws
    /// `ConfigurationException.MissingArgument`; the caller reports it).
    #[must_use]
    pub fn parse_arg(args: &[String]) -> Option<Self> {
        if args.len() < 2 {
            return None;
        }
        let mut entry = RslEntry::new(args[0].clone());
        let mut i = 1;
        while i < args.len() {
            let url = args[i].clone();
            if url.is_empty() {
                return None;
            }
            let policy = args.get(i + 1).cloned().unwrap_or_default();
            entry.url_pairs.push((url, policy));
            i += 2;
        }
        Some(entry)
    }
}

/// The full `-runtime-shared-library-path` list plus the
/// `-static-link-runtime-shared-libraries` override.
/// Mirrors `Configuration.rslPathInfoList` + `getStaticLinkRsl`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RslConfig {
    pub entries: Vec<RslEntry>,
    /// When true, RSL SWCs link statically: no SWC is excluded from the
    /// link and no RSL URLs are emitted. Mirrors `getStaticLinkRsl()`.
    pub static_link: bool,
}

impl RslConfig {
    #[must_use]
    pub fn new() -> Self {
        RslConfig::default()
    }

    /// SWC paths excluded from the link (link-against only).
    /// Mirrors `Configuration.getRslExcludedLibraries`: empty when
    /// statically linked.
    #[must_use]
    pub fn excluded_swc_paths(&self) -> Vec<&str> {
        if self.static_link {
            return Vec::new();
        }
        self.entries.iter().map(|e| e.swc_path.as_str()).collect()
    }

    /// `true` when `swc_path` names an RSL of this config.
    #[must_use]
    pub fn is_rsl(&self, swc_path: &str) -> bool {
        !self.static_link && self.entries.iter().any(|e| e.swc_path == swc_path)
    }
}

// ---------------------------------------------------------------------------
// Phase-6 RSL digest errors + dynamic-RSL link entries.
// ---------------------------------------------------------------------------

/// `SwcException.DigestsNotWritten` body (en, byte-exact incl. the upstream
/// `compatibile` typo). Fires for a digest-less (2.0.1-compat) SWC used with
/// `-runtime-shared-library-path`.
pub const DIGESTS_NOT_WRITTEN_MSG: &str = "A 2.0.1 compatibile SWC does not support digests. This swc may not be used with the -runtime-shared-library-path option.";

/// `MissingArgument` body for a short `-runtime-shared-library-path` group.
#[must_use]
pub fn missing_rsl_url_msg() -> String {
    "configuration variable 'runtime-shared-library-path' requires a value for 'rsl-url'"
        .to_string()
}

/// Digest-less RSL usage: the catalog records no digest for `library_path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RslDigestError {
    pub swc_path: String,
    pub message: String,
}

impl RslDigestError {
    pub fn digests_not_written(swc_path: impl Into<String>) -> Self {
        Self {
            swc_path: swc_path.into(),
            message: DIGESTS_NOT_WRITTEN_MSG.to_string(),
        }
    }
}

impl std::fmt::Display for RslDigestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for RslDigestError {}

/// Fail when `catalog` records no digest for `library_path` (the
/// digest-less-SWC + `-runtime-shared-library-path` edge). `signed` selects
/// which digest slot is required: signed RSL URLs (`.swz`) need the signed
/// digest, unsigned URLs the unsigned one (mirrors `Swc.getDigest` +
/// `RslPathInfo.isRslUrlSigned`).
pub fn check_rsl_digest(
    catalog: &crate::types::SwcCatalog,
    library_path: &str,
    swc_path: &str,
    signed: bool,
) -> Result<(), RslDigestError> {
    let key = create_digest_hash_value(crate::types::Digest::SHA_256, signed);
    let has = catalog
        .libraries
        .get(library_path)
        .is_some_and(|lib| lib.digests.iter().any(|d| d.hash_key() == key));
    if has {
        Ok(())
    } else {
        Err(RslDigestError::digests_not_written(swc_path))
    }
}

/// One runtime load entry for the SWF/link output: the RSL URL the player
/// fetches, its policy-file URL, the signed flag (`.swz`), and the catalog
/// digest the player verifies against (`None` = digest-less, i.e. the
/// `DigestsNotWritten` edge above — the linker still records the URL, the
/// runtime verification is what fails).
///
/// This is the data the reference `FlexMovie`/link report carries for
/// dynamic RSLs (load order = primary first, failovers after; cross-domain
/// RSL = primary + failover pair). Linker tag emission itself is
/// sibling-owned (`flex-linker`); this struct is the thin handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RslLinkEntry {
    pub swc_path: String,
    pub rsl_url: String,
    pub policy_file_url: String,
    pub signed: bool,
    pub digest: Option<String>,
}

impl RslLinkEntry {
    /// Reference driver line fragment for link-report wiring
    /// (`rsl-url (+signed) + digest-or-absent`).
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "{} signed={} digest={}",
            self.rsl_url,
            self.signed,
            self.digest.as_deref().unwrap_or("absent")
        )
    }
}

/// Expand one [`RslEntry`] into per-URL link entries, joining each URL's
/// signedness (`.swz`) to the matching catalog digest slot. `catalog` may be
/// `None` (SWC bytes unavailable — e.g. hermetic runs): digests are then
/// `None` and the caller reports `DigestsNotWritten` where the reference
/// requires it.
#[must_use]
pub fn collect_rsl_links(
    entry: &RslEntry,
    catalog: Option<&crate::types::SwcCatalog>,
) -> Vec<RslLinkEntry> {
    entry
        .url_pairs
        .iter()
        .map(|(url, policy)| {
            let signed = is_signed_rsl_url(url);
            let key = create_digest_hash_value(crate::types::Digest::SHA_256, signed);
            let digest = catalog
                .and_then(|c| c.libraries.get(crate::archive::LIBRARY_SWF))
                .and_then(|lib| {
                    lib.digests
                        .iter()
                        .find(|d| d.hash_key() == key)
                        .map(|d| d.value.clone())
                });
            RslLinkEntry {
                swc_path: entry.swc_path.clone(),
                rsl_url: url.clone(),
                policy_file_url: policy.clone(),
                signed,
                digest,
            }
        })
        .collect()
}

/// `true` when RSLs link dynamically (excluded from the link, loaded at
/// runtime): `!static_link`. Mirrors `getStaticLinkRsl() == false`, when
/// `getRslExcludedLibraries()` is non-empty and the SWF carries the RSL
/// entries instead of the linked code.
#[must_use]
pub fn is_dynamic_rsl(static_link: bool) -> bool {
    !static_link
}

/// Verify every RSL URL's digest slot against `catalog`: signed (`.swz`)
/// URLs need the signed digest, unsigned URLs the unsigned one (mirrors
/// `PreLink.codegenRslInfoObject`, which logs `MissingSignedLibraryDigest`
/// / `MissingUnsignedLibraryDigest` when the slot is empty).
///
/// Returns one [`RslDigestError`] per digest-less SWC (deduped by path).
/// `catalog == None` (SWC bytes unavailable) reports every entry.
#[must_use]
pub fn verify_rsl_entries(
    entries: &[RslEntry],
    catalog: Option<&crate::types::SwcCatalog>,
) -> Vec<RslDigestError> {
    let mut out: Vec<RslDigestError> = Vec::new();
    for entry in entries {
        for (url, _) in &entry.url_pairs {
            let signed = is_signed_rsl_url(url);
            let key = create_digest_hash_value(crate::types::Digest::SHA_256, signed);
            let has = catalog
                .and_then(|c| c.libraries.get(crate::archive::LIBRARY_SWF))
                .is_some_and(|lib| lib.digests.iter().any(|d| d.hash_key() == key));
            if !has && !out.iter().any(|e| e.swc_path == entry.swc_path) {
                out.push(RslDigestError::digests_not_written(entry.swc_path.clone()));
            }
        }
    }
    out
}

/// Expand a whole [`RslConfig`] into per-URL link entries in load order.
/// `static_link` yields an empty plan (all RSL SWCs link statically, like
/// `getRslPathInfo()` returning empty). `catalog` joins digests when
/// available; `None` leaves them absent (the `DigestsNotWritten` edge).
#[must_use]
pub fn collect_all_rsl_links(
    config: &RslConfig,
    catalog: Option<&crate::types::SwcCatalog>,
) -> Vec<RslLinkEntry> {
    if config.static_link {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in &config.entries {
        out.extend(collect_rsl_links(entry, catalog));
    }
    out
}
