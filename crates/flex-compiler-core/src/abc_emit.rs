//! asc-frontend AST → real ABC bytes via the `abc` emitter.
//!
//! Java counterpart: the `macromedia.asc.embedding.avmplus.*Builder` chain
//! driving `ActionBlockEmitter` into `macromedia.abc.Encoder`. Here the
//! [`abc`] crate owns that backend; this module is the thin call boundary so
//! every adapter (`asc`, `mxml`, `css`) feeds generated code through one path.
//!
//! On success [`CompilationUnit::bytes`](crate::CompilationUnit::bytes)
//! carries a complete ABC image (`minor 16 / major 46`); on failure the
//! caller maps the message onto [`crate::Stage::Generate`]. There is no
//! UTF-8 fallback: a unit that cannot emit is a compile error, not a
//! placeholder.
//!
//! Base-class chains (`PlayerglobalChains`): the reference script-init and
//! `cinit`/`iinit` dances walk the full compiled-library ancestry (`Object`
//! through the direct base), so the emitter needs those links. They come
//! from the `playerglobal.swc` the compile targets (resolved from
//! `PLAYERGLOBAL_HOME` / `FLEX_HOME`, cached per process); without them
//! emission falls back to the same-file walk exactly as before.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use asc_frontend::ast::Program;

/// Bytecode-emission knobs mirroring the Flex `As3Configuration`
/// slice `BytecodeEmitter` reads (`debug` for `Debug*` info and the
/// `MetaDataEvaluator` go-to-definition entries;
/// `keep-as3-metadata` naming `Embed` for the `keepEmbed` gate).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmitOptions {
    /// `-compiler.debug`: keep method/parameter debug names and
    /// synthesize `__go_to_definition_help` metadata entries.
    pub debug: bool,
    /// `-compiler.keep-as3-metadata` names `Embed`: keep `[Embed]`
    /// trait metadata instead of stripping it.
    pub keep_embed_metadata: bool,
    /// MXML-generated document class: namespace-variable loads use
    /// `Namespace(pkg)`-kind QNames (see the emitter knob).
    pub mxml_document: bool,
    /// Generated-line → original-line map for `DebugLine`/`DebugLocal`
    /// (MXML units; `None` = identity).
    pub debug_line_map: Option<Vec<Option<u32>>>,
    /// 1-based line past the last source line (implicit-`iinit` position).
    pub source_eof_line: Option<u32>,
}

/// Emit one ABC image for an already-parsed program, with the
/// process-wide playerglobal chains when they resolve.
pub fn emit_program_abc(program: &Program) -> Result<Vec<u8>, String> {
    let chains = playerglobal_chains();
    emit_program_abc_with(
        program,
        chains.map(|c| c as &dyn abc::emitter::ClassChainSource),
    )
}

/// Emit one ABC image with an explicit chain source (`None` keeps the
/// same-file fallback) and default [`EmitOptions`].
pub fn emit_program_abc_with(
    program: &Program,
    chains: Option<&dyn abc::emitter::ClassChainSource>,
) -> Result<Vec<u8>, String> {
    emit_program_abc_with_opts(program, chains, &EmitOptions::default())
}

/// Emit with explicit chain source and [`EmitOptions`].
///
/// This boundary mirrors Flex `BytecodeEmitter` (not pure-ASC
/// `ActionBlockEmitter`): `[Embed]` metadata is stripped at trait
/// attach because it can leak system paths, unless
/// `-compiler.keep-as3-metadata` names `Embed`
/// ([`EmitOptions::keep_embed_metadata`]). Every other annotation
/// survives to the unit; PostLink filtering happens later in the
/// merge.
pub fn emit_program_abc_with_opts(
    program: &Program,
    chains: Option<&dyn abc::emitter::ClassChainSource>,
    opts: &EmitOptions,
) -> Result<Vec<u8>, String> {
    let mut emitter = abc::Emitter::new();
    emitter.set_strip_embed_metadata(!opts.keep_embed_metadata);
    emitter.set_debug(opts.debug);
    emitter.set_ns_var_kind_namespace(opts.mxml_document);
    emitter.set_debug_ops(opts.debug);
    emitter.set_omit_trace(!opts.debug);
    emitter.set_debug_line_map(opts.debug_line_map.clone());
    emitter.set_source_eof_line(opts.source_eof_line);
    emitter
        .emit_program_with(program, chains)
        .map_err(|err| err.to_string())?;
    Ok(emitter.finish())
}

/// Emit with the forward-reference placeholder set (see
/// [`abc::Emitter::set_placeholders`]): dotted `pkg.Class` keys whose
/// package slots the reference joint compile left as placeholders.
pub fn emit_program_abc_with_placeholders<S: std::hash::BuildHasher>(
    program: &Program,
    placeholders: std::collections::HashSet<String, S>,
) -> Result<Vec<u8>, String> {
    emit_program_abc_with_placeholders_opts(
        program,
        placeholders,
        &EmitOptions::default(),
        None,
        &abc::emitter::ExternalClasses::default(),
    )
}

/// Emit with placeholders and explicit [`EmitOptions`] (the
/// production `generate` tail; same `BytecodeEmitter` rules as
/// [`emit_program_abc_with_opts`]).
pub fn emit_program_abc_with_placeholders_opts<S: std::hash::BuildHasher>(
    program: &Program,
    placeholders: std::collections::HashSet<String, S>,
    opts: &EmitOptions,
    source_name: Option<&str>,
    external_classes: &abc::emitter::ExternalClasses,
) -> Result<Vec<u8>, String> {
    let chains = playerglobal_chains();
    let mut emitter = abc::Emitter::new();
    emitter.set_strip_embed_metadata(!opts.keep_embed_metadata);
    emitter.set_debug(opts.debug);
    emitter.set_ns_var_kind_namespace(opts.mxml_document);
    emitter.set_debug_ops(opts.debug);
    emitter.set_omit_trace(!opts.debug);
    emitter.set_debug_line_map(opts.debug_line_map.clone());
    emitter.set_source_eof_line(opts.source_eof_line);
    emitter.set_placeholders(placeholders);
    emitter.set_source_name(source_name.map(str::to_string));
    emitter.set_external_classes(external_classes.clone());
    emitter
        .emit_program_with(
            program,
            chains.map(|c| c as &dyn abc::emitter::ClassChainSource),
        )
        .map_err(|err| err.to_string())?;
    Ok(emitter.finish())
}

/// Parse AS3 text (adapter-generated code) and emit one ABC image.
pub fn emit_source_abc(text: &str) -> Result<Vec<u8>, String> {
    let program = asc_frontend::parser::parse(text).map_err(|err| err.to_string())?;
    emit_program_abc(&program)
}

/// Tiny ABC for the synthetic `_framework_version` stamp unit (see
/// [`crate::prelink`]): a default-package class with no members, so the
/// linker never sees non-ABC bytes from this crate.
pub fn emit_version_stamp_abc() -> Result<Vec<u8>, String> {
    emit_source_abc("package { public class _FrameworkVersion { } }")
}

/// Compiled-library inheritance map (`dotted class -> dotted super`) for
/// the emitter's [`abc::emitter::ClassChainSource`]: the reference
/// `pushStaticScopesHelper` walk continues past same-file sources into
/// `playerglobal` (and any other compiled library the driver links).
#[derive(Clone, Debug, Default)]
pub struct PlayerglobalChains {
    supers: HashMap<String, String>,
    /// Namespace definition values (`mx.core.mx_internal` → URI).
    namespaces: HashMap<String, String>,
}

impl PlayerglobalChains {
    /// Build from an already-decoded map (tests, custom toolchains).
    #[must_use]
    pub fn new(supers: HashMap<String, String>) -> Self {
        Self {
            supers,
            namespaces: HashMap::new(),
        }
    }

    /// Attach namespace-definition values (tests, custom toolchains).
    #[must_use]
    pub fn with_namespaces(mut self, namespaces: HashMap<String, String>) -> Self {
        self.namespaces = namespaces;
        self
    }

    /// Empty map (same-file fallback only, like no chain source at all).
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Build from one `.swc` file path.
    pub fn from_swc(path: &Path) -> Result<Self, String> {
        let supers = flex_swc::superclass_map_from_swc(path).map_err(|err| err.to_string())?;
        let namespaces =
            flex_swc::namespace_value_map_from_swc(path).map_err(|err| err.to_string())?;
        Ok(Self { supers, namespaces })
    }

    /// Number of recorded super links (diagnostics only).
    #[must_use]
    pub fn len(&self) -> usize {
        self.supers.len()
    }

    /// Whether the map carries no links.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.supers.is_empty()
    }
}

impl abc::emitter::ClassChainSource for PlayerglobalChains {
    fn chain_for(&self, _package: &str, _class: &str) -> Option<Vec<String>> {
        None
    }

    fn chain_from_base(&self, dotted_base: &str) -> Option<Vec<String>> {
        flex_swc::ancestor_chain(&self.supers, dotted_base)
    }

    fn namespace_value(&self, dotted: &str) -> Option<String> {
        self.namespaces.get(dotted).cloned()
    }
}

/// Process-wide playerglobal chains: every `playerglobal.swc` found under
/// `PLAYERGLOBAL_HOME` (else `FLEX_HOME/frameworks/libs/player`) is
/// decoded once and merged (first entry wins). `None` when the SDK is not
/// configured (`FLEX_NO_CHAINS=1` also disables) — emission then keeps the
/// same-file fallback exactly as before.
pub fn playerglobal_chains() -> Option<&'static PlayerglobalChains> {
    static CHAINS: std::sync::OnceLock<Option<PlayerglobalChains>> = std::sync::OnceLock::new();
    CHAINS.get_or_init(load_playerglobal_chains).as_ref()
}

/// Superclass chain of a playerglobal class (dotted, most-ancestral first,
/// the class included); empty when the SDK chains are unavailable or the
/// class is unknown. The link report uses it to tell base-class ancestors
/// (spliced into the pool, never per-use edges) from real references.
#[must_use]
pub fn playerglobal_ancestors(dotted_class: &str) -> Vec<String> {
    use abc::emitter::ClassChainSource;
    playerglobal_chains()
        .and_then(|chains| chains.chain_from_base(dotted_class))
        .unwrap_or_default()
}

/// Candidate `playerglobal.swc` paths, most relevant first.
fn playerglobal_candidates() -> Vec<PathBuf> {
    if std::env::var("FLEX_NO_CHAINS").is_ok() {
        return Vec::new();
    }
    let mut roots = Vec::new();
    for key in ["PLAYERGLOBAL_HOME", "FLEX_HOME"] {
        if let Ok(dir) = std::env::var(key) {
            let dir = PathBuf::from(dir);
            if key == "FLEX_HOME" {
                roots.push(dir.join("frameworks/libs/player"));
            } else {
                roots.push(dir);
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        if root.is_file() {
            out.push(root);
            continue;
        }
        let direct = root.join("playerglobal.swc");
        if direct.is_file() {
            out.push(direct);
        }
        // Versioned layouts (`player/10.2/playerglobal.swc`, ...):
        // `10.2` first (the fabricated corpus target), then the rest in
        // version order so every local hierarchy resolves identically.
        let mut versioned: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.filter_map(Result::ok) {
                let candidate = entry.path().join("playerglobal.swc");
                if candidate.is_file() {
                    versioned.push(candidate);
                }
            }
        }
        versioned.sort();
        // The fabricated corpus targets 10.2: prefer it when present, so
        // every local hierarchy resolves identically across machines.
        versioned.sort_by_key(|path| {
            let is_default = path
                .parent()
                .and_then(|parent| parent.file_name())
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == "10.2");
            // `false` sorts first: 10.2 wins when present.
            !is_default
        });
        out.extend(versioned);
    }
    out
}

fn load_playerglobal_chains() -> Option<PlayerglobalChains> {
    let mut merged: HashMap<String, String> = HashMap::new();
    let mut namespaces: HashMap<String, String> = HashMap::new();
    let mut candidates = playerglobal_candidates();
    // Framework libraries carry the Flex superclass chains the reference
    // script-init dances walk (`mx.managers.SystemManager` ancestry is
    // not in playerglobal); merged after playerglobal (first wins).
    candidates.extend(framework_lib_candidates());
    for candidate in candidates {
        if let Ok(chains) = PlayerglobalChains::from_swc(&candidate) {
            flex_swc::merge_superclass_maps(&mut merged, chains.supers);
            flex_swc::merge_namespace_value_maps(&mut namespaces, chains.namespaces);
        }
    }
    if merged.is_empty() {
        None
    } else {
        Some(PlayerglobalChains::new(merged).with_namespaces(namespaces))
    }
}

/// Framework `.swc` paths under the libs directory holding playerglobal
/// (`frameworks/libs/*.swc`), sorted for determinism.
fn framework_lib_candidates() -> Vec<PathBuf> {
    if std::env::var("FLEX_NO_CHAINS").is_ok() {
        return Vec::new();
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    for key in ["PLAYERGLOBAL_HOME", "FLEX_HOME"] {
        if let Ok(dir) = std::env::var(key) {
            let dir = PathBuf::from(dir);
            if key == "FLEX_HOME" {
                dirs.push(dir.join("frameworks/libs"));
            } else if let Some(parent) = dir.parent() {
                // `PLAYERGLOBAL_HOME` points at `libs/player`; the
                // framework libraries sit in its parent.
                dirs.push(parent.to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "swc") && path.is_file() {
                    out.push(path);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
