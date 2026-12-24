//! Two-frame FlexMovie path for `mxmlc` (blockers 3 + 10, CLI side).
//!
//! Java counterparts:
//!
//! - `FlexMovie.prelink` (`buildFrames` over `CompilationUnit.loaderClass`,
//!   `FlexMovie.java:130-139`)
//!   → [`infer_bootstrap`]: an MXML root unit carrying a recorded
//!   `loaderClass` (generated `[Frame(factoryClass=…)]` from
//!   `DocumentBuilder.generateLoaderInfo`, `DocumentBuilder.java:
//!   1253-1273`) puts that generated loader on frame 1 — Application
//!   (`_<App>_mx_managers_SystemManager`) and Module
//!   (`_<App>_mx_core_FlexModuleFactory`) roots alike; without a
//!   recorded class the text probe keeps the Application frame, CSS
//!   targets and AS roots directly extending `mx.modules.ModuleBase`
//!   get `<Base>_mx_core_FlexModuleFactory` (mirrors the style-module /
//!   resource-module factory frame), everything else links single-frame
//!   like `SimpleMovie`.
//! - `FlexMovie.generate` (per-frame `DependencyWalker.traverse`, externs
//!   only on the last frame) → [`link_movie`]: frame shells + `SymbolClass`
//!   wiring via `ash_linker::movie::emit_movie`; every linked ABC lands on
//!   the app frame merged like `PostLink` (`ash_abc_core::merge_abcs`, same order and
//!   options as `AbcMergePostLink`). Per-frame dependency assignment is
//!   still open (blocker 2/5) — documented below.
//! - `SimpleMovie` ctor (`flex2.linker`) + `PreLink.swfmetadata` →
//!   [`resolve_movie_settings`]: stage size, background color, frame rate,
//!   script limits, `use-network` and page title from `[SWF(...)]` source
//!   metadata first, then CLI flags, then `<flex-config.xml>` extras
//!   ([`staging::ExtraConfig`]), then baked defaults.
//! - `FramesConfiguration.cfgFrame` (`-frames.frame`) → [`FrameEntry`]
//!   plumbing: extra frames append after the app frame, label-faithful, with
//!   stub ABCs until per-frame assignment lands.
//!
//! Explicitly NOT covered (still open, counted in the matrix, never hidden):
//!
//! - Real loader ABC bytes: frame 1 carries a stub (`minimal_abc_bytes`);
//!   the generated `_…_SystemManager` / `_…_FlexModuleFactory` units are
//!   PreLink codegen (sibling work).
//! - SWC asset `Define*` / `ExportAssets` tags: no `SwcLibrary` asset flow
//!   yet (sibling work), so frame-2 `SymbolClass` asset bindings are absent
//!   and frame-2 `SymbolClass` is omitted (reference binds assets only, no
//!   app class, on that frame — emitting an empty tag would be a new shape
//!   the reference never has).
//! - `EnableDebugger` uuid (`DebugID` — Ruffle 0.4 has no writer),
//!   `useDirectBlit`/`useGPU` (`FileAttributes` bits Ruffle cannot
//!   represent), `widthPercent`/`heightPercent` (Movie-level, never tagged).
//! - Page title is parsed and retained but never emitted: it is HTML-wrapper
//!   level in the reference, not a SWF tag.
//! - `-compiler.optimize=false` per-script names: honored end-to-end
//!   (`frame_abcs` takes the unmerged branch on `debug || !optimize`,
//!   mirroring the skipped PostLink merge; the peephole gate is the
//!   only other consumer of the flag).
//! - Stage 4 ABC passes are a separate explicit opt-in
//!   (`-optimizer.optimize`, resolved in `cli::optimizer_flags` and
//!   applied in `link_movie_reported`); the resolved historic
//!   `compiler.optimize` value never enables them by itself.
//! - Stage 5b tree shaking additionally needs SWF reachability
//!   roots: `movie::optroots` extracts them (document class,
//!   `SymbolClass`, `ExportAssets`, frame entries) from the same
//!   structures the emit uses and passes them to the optimizer
//!   only for a provably closed movie (single merged ABC unit,
//!   no loader/RSL/registration/extra-frame shapes); otherwise
//!   the pass is skipped with a bounded not-closed reason.
//! - Invalid `[SWF(...)]` / root-attribute values fall back silently to the
//!   next layer (the reference logs `CouldNotParseNumber`; failing the link
//!   on a cosmetic stamp would be new behavior — the deviation is noted,
//!   not hidden).
/// Baked defaults (mirror `Configuration`: 500×375, 24 fps, 1000/60;
/// background white from `DefaultsConfigurator.java:166`, overriding the
/// unset field default `0x50727E` at `Configuration.java:539`).
pub const DEFAULT_WIDTH: u32 = 500;
pub const DEFAULT_HEIGHT: u32 = 375;
pub const DEFAULT_FRAME_RATE: u32 = 24;
pub const DEFAULT_RECURSION_LIMIT: u16 = 1000;
pub const DEFAULT_TIME_LIMIT: u16 = 60;
pub const DEFAULT_BACKGROUND: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);

/// `[SWF(...)]` source metadata (mirrors `CompilationUnit.swfMetaData` as
/// read by `PreLink.swfmetadata`; raw strings, resolved later).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SwfMeta {
    pub width: Option<String>,
    pub height: Option<String>,
    pub background_color: Option<String>,
    pub page_title: Option<String>,
    pub frame_rate: Option<String>,
    pub script_recursion_limit: Option<String>,
    pub script_time_limit: Option<String>,
}

/// CLI movie overrides (Java `-default-size`, `-default-background-color`,
/// `-default-script-limits`, `-default-frame-rate`, `-use-network`).
/// `None` = flag absent = fall through to the config file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MovieOverrides {
    pub size: Option<(u32, u32)>,
    pub background: Option<(u8, u8, u8)>,
    pub frame_rate: Option<u32>,
    pub script_limits: Option<(u16, u16)>,
    pub use_network: Option<bool>,
    /// `-metadata.*` / `-raw-metadata` (replaces the config category when
    /// supplied). Not a stage setting; carried here because it is a CLI
    /// movie option resolved at the same point.
    pub metadata: metadata::MetadataConfig,
}

/// Resolved movie settings (one layer above `FlexMovieConfig`: typed,
/// volatile-free, page title retained for the record).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieSettings {
    pub width: u32,
    pub height: u32,
    pub background: (u8, u8, u8),
    pub frame_rate: u32,
    pub use_network: bool,
    pub script_limits: (u16, u16),
    pub page_title: Option<String>,
}

impl Default for MovieSettings {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            background: DEFAULT_BACKGROUND,
            frame_rate: DEFAULT_FRAME_RATE,
            use_network: true,
            script_limits: (DEFAULT_RECURSION_LIMIT, DEFAULT_TIME_LIMIT),
            page_title: None,
        }
    }
}

pub mod asset_block;
pub mod asset_order;
pub mod assets;
pub mod assets_resolved;
pub mod frame_abcs;
pub mod frame_claims;
pub mod frames;
pub mod link;
pub mod link_optimize;
pub mod meta;
pub mod metadata;
pub mod optroots;
pub mod reach;
pub mod settings;
