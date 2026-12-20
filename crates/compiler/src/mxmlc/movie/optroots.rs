//! Stage 5b SWF reachability roots for tree shaking: extraction
//! from the movie structures the link already computes, plus the
//! conservative closed-world gate that decides whether those
//! roots may be passed to the ABC optimizer at all (see
//!).
//!
//! Root model (grounded in `movie::link::link_movie_reported`):
//! the SWF around a frame ABC reaches AS definitions only
//! through named bindings —
//!
//! - the document class: `FlexMovieSpec.top_level_class`, emitted
//!   as the id-0 `SymbolClass` link on frame 1 (`build_frames`:
//!   the loader class for preloaded movies, else the app class;
//!   an XFL registration document record overrides it);
//! - frame `SymbolClass` bindings (`FlexSymbol.class_name`):
//!   character id → class the player instantiates/looks up for
//!   that character (asset classes staged by
//!   `prepare_asset_block`, timeline symbols from registration
//!   records);
//! - `ExportAssets` entries (`FlexExport.name`): names the host
//!   / `ApplicationDomain` lookup can reach a definition by —
//!   treated as roots conservatively (an export name matching
//!   no class in the ABC is a harmless extra root string);
//! - `-frames.frame` entries (`FrameEntry.classes`): classes the
//!   reference exports on their extra frames.
//!
//! Extraction is always possible; *using* the roots is not.
//! Removal is provably safe only for a closed world: exactly
//! one merged ABC unit in the whole movie (no loader frame, no
//! unmerged per-script units, no extra-frame ABCs, no timeline
//! registration ABCs), no dynamic RSL loading, and a document
//! class. Anything else is `NotClosed` with a bounded reason —
//! roots are never guessed.

use ash_linker::movie::{FlexExport, FlexSymbol};
use ash_linker::{FlexBootstrap, RegistrationOutputs, format_symbol_class_name};

use crate::mxmlc::staging::FrameEntry;

/// SWF-level reachability roots extracted from the movie
/// structures, per source (dotted `SymbolClass` spelling).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwfReachabilityRoots {
    /// Effective document class (`top_level_class` after the
    /// registration override; `None` when the name is empty).
    pub document_class: Option<String>,
    /// Frame `SymbolClass` class names (asset bindings).
    pub symbol_classes: Vec<String>,
    /// `ExportAssets` names.
    pub export_assets: Vec<String>,
    /// `-frames.frame` class names (extra-frame exports).
    pub frame_classes: Vec<String>,
    /// Timeline registration `SymbolClass` class names.
    pub registration_symbols: Vec<String>,
}

fn dotted(name: &str) -> Option<String> {
    let formatted = format_symbol_class_name(name);
    (!formatted.is_empty()).then_some(formatted)
}

impl SwfReachabilityRoots {
    /// Extract roots from the same structures `link_movie_reported`
    /// emits: the bootstrap (document/loader class), the staged
    /// asset block's `SymbolClass`/`ExportAssets` lists, the
    /// `-frames.frame` entries, and the XFL registration outputs.
    #[must_use]
    pub fn from_movie(
        bootstrap: &FlexBootstrap,
        asset_symbols: &[FlexSymbol],
        asset_exports: &[FlexExport],
        extra_frames: &[FrameEntry],
        registration: &RegistrationOutputs,
    ) -> Self {
        // Mirror `build_frames` + the registration override in
        // `link_movie_reported`: document class = registration
        // root if present, else loader (preloaded) or app class.
        let document_class = registration
            .root_class
            .as_deref()
            .and_then(dotted)
            .or_else(|| {
                dotted(
                    bootstrap
                        .loader_class
                        .as_deref()
                        .unwrap_or(&bootstrap.app_class),
                )
            });
        Self {
            document_class,
            symbol_classes: asset_symbols
                .iter()
                .filter_map(|s| dotted(&s.class_name))
                .collect(),
            export_assets: asset_exports
                .iter()
                .filter_map(|e| dotted(&e.name))
                .collect(),
            frame_classes: extra_frames
                .iter()
                .flat_map(|frame| frame.classes.iter())
                .filter_map(|c| dotted(c))
                .collect(),
            registration_symbols: registration
                .symbols
                .iter()
                .filter_map(|s| dotted(&s.class_name))
                .collect(),
        }
    }

    /// The combined root set in source order (document,
    /// `SymbolClass`, `ExportAssets`, frame entries, registration
    /// symbols), deduplicated keeping the first occurrence.
    #[must_use]
    pub fn combined(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut push = |name: &str| {
            if !name.is_empty() && !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        };
        if let Some(doc) = &self.document_class {
            push(doc);
        }
        for name in self
            .symbol_classes
            .iter()
            .chain(&self.export_assets)
            .chain(&self.frame_classes)
            .chain(&self.registration_symbols)
        {
            push(name);
        }
        out
    }
}

/// Movie-shape facts the closed-world gate decides on. All are
/// computed by `link_movie_reported` from inputs it already has
/// before the optimize point (bootstrap, merged frame ABCs,
/// RSL list, registration outputs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "five independent movie-shape facts the gate matches on; an enum would hide which shapes co-occur"
)]
pub struct ClosedWorldShape {
    /// Dynamic RSL links present: external code loads into the
    /// domain at runtime and may reach definitions by name.
    pub rsl_present: bool,
    /// A loader frame exists (preloaded/module movies): the
    /// generated loader instantiates the app class from a
    /// separate ABC unit, invisible to the app ABC analysis.
    pub loader_present: bool,
    /// XFL timeline registration records are present (timeline
    /// symbols/root override; symbol records also carry their
    /// own unmerged `DoABC2` units).
    pub registration_present: bool,
    /// `-frames.frame` entries exist: classes export on extra
    /// frames whose ABCs are separate units.
    pub extra_frames_present: bool,
    /// More than one ABC unit would be embedded (unmerged
    /// per-script `extra`s, extra-frame ABCs, loader ABC, …):
    /// per-unit analysis cannot see cross-unit references.
    pub multiple_units: bool,
}

/// Closed-world gate: `Closed(combined roots)` only when the
/// movie shape proves the extracted roots complete — a single
/// merged ABC unit, no loader/RSL/registration/extra-frame
/// shapes, and a document class. Otherwise `NotClosed` with the
/// first matching bounded reason (RSL, loader, registration,
/// extra frames, multiple units, no document — in that order).
#[must_use]
pub fn closed_world_roots(
    roots: &SwfReachabilityRoots,
    shape: &ClosedWorldShape,
) -> ash_abc_core::TreeShakeRoots {
    use ash_abc_core::optimizer::reach::{
        SKIP_NOT_CLOSED_EXTRA_FRAMES, SKIP_NOT_CLOSED_LOADER, SKIP_NOT_CLOSED_MULTI_UNIT,
        SKIP_NOT_CLOSED_NO_DOCUMENT, SKIP_NOT_CLOSED_REGISTRATION, SKIP_NOT_CLOSED_RSL,
    };
    if shape.rsl_present {
        return ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_RSL);
    }
    if shape.loader_present {
        return ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_LOADER);
    }
    if shape.registration_present {
        return ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_REGISTRATION);
    }
    if shape.extra_frames_present {
        return ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_EXTRA_FRAMES);
    }
    if shape.multiple_units {
        return ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_MULTI_UNIT);
    }
    if roots.document_class.is_none() {
        return ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_NO_DOCUMENT);
    }
    ash_abc_core::TreeShakeRoots::Closed(roots.combined())
}
