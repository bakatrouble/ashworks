//! XFL timeline adapter (timeline-integration-spec §4/§8): opens
//! packages, injects the payload timeline generator into
//! flex-xfl-compile's `Lowerer`, and hands document tags +
//! `timeline_classes()` to linker staging.
//!
//! Decision (spec §9): flex-compiler-core depends on flex-xfl
//! DIRECTLY (workspace edge, acyclic — flex-xfl depends only on
//! roxmltree/zip/thiserror), not via flex-xfl-compile re-exports.
//! flex-xfl-compile owns the lowering seam (`TimelineGenerator`
//! injection, `Lowerer::timeline_classes()`); its writer-side
//! request shape (§8.3 `TimelineIdentity::Document` carrying
//! `<pkg>_fla`, `TimelineRequest.instance_slots`) and document
//! invocation site (§8.4 `lower_document_with_package_and_generator`)
//! have landed, so this adapter is the §4 owner layer: package
//! opening (step 1), the generator closure (step 2), and the
//! `(tags, timeline_classes)` hand-off (step 3, pre-staging).
//! Registering those triples as `SymbolClass`/`DoAbc2` tags
//! (§3 staging + id remap) remains linker/compc wiring.

use std::path::Path;

use ash_xfl_compile::{
    FileResolver, Lowerer, TimelineClasses, TimelineGenerator, TimelineIdentity,
};

use crate::abc_emit::{EmitOptions, InstanceSlot};

use ash_xfl::{DomDocument, SymbolItem, XflError, XflPackage};

/// The payload timeline generator for flex-media's seam (spec
/// §4 step 2): symbol identities reduce to their simple class
/// name (`emit_timeline_class`), document identities dispatch to
/// the qualified variant (`emit_document_timeline_class`) with
/// the request's instance slots; generation errors decline
/// (`None`), gating exactly as a scriptless timeline gates.
pub fn timeline_generator(opts: EmitOptions) -> TimelineGenerator<'static> {
    Box::new(move |request| {
        let frames: Vec<crate::abc_emit::FrameScript<'_>> = request
            .frames
            .iter()
            .map(|frame| crate::abc_emit::FrameScript {
                frame_index: frame.frame_index,
                source: &frame.source,
            })
            .collect();
        match request.identity {
            TimelineIdentity::Symbol(full) => {
                let simple = full.rsplit('/').next().unwrap_or(full);
                crate::abc_emit::emit_timeline_class(simple, &frames, &opts).ok()
            }
            TimelineIdentity::Document(package) => {
                let slots: Vec<InstanceSlot<'_>> = request
                    .instance_slots
                    .iter()
                    .map(|slot| InstanceSlot {
                        name: &slot.name,
                        type_qname: &slot.type_qname,
                    })
                    .collect();
                crate::abc_emit::emit_document_timeline_class(package, &frames, &slots, &opts).ok()
            }
        }
    })
}

/// Open an XFL package and parse its document + symbols (spec
/// §4 step 1), resolving symbols on a default-sized bounded
/// pool (see [`open_package_with_jobs`]).
///
/// # Errors
/// Propagates the underlying `ash_xfl` open/parse failures.
pub fn open_package(path: &Path) -> Result<(XflPackage, DomDocument, Vec<SymbolItem>), XflError> {
    open_package_with_jobs(path, 0)
}

/// Like [`open_package`], passing the caller's worker cap
/// down to symbol resolution: `jobs == 0` uses the default
/// (available parallelism), `jobs == 1` is a pool of one
/// worker, and `jobs > 1` caps the pool. A caller already
/// inside an outer pool passes `1` or its share (the
/// resolved 1-worker pool executes independently — pools
/// never nest via submit-and-wait on the same pool).
/// This adapter has no outer-pool caller today — it is
/// invoked once per package, off-pool — so pass-down (not
/// decline) is the default; a future parallel-across-units
/// caller must pass `1` or its share.
///
/// # Errors
/// Propagates the underlying `ash_xfl` open/parse failures.
pub fn open_package_with_jobs(
    path: &Path,
    jobs: usize,
) -> Result<(XflPackage, DomDocument, Vec<SymbolItem>), XflError> {
    let package = XflPackage::open(path)?;
    let document = package.parse_document()?;
    let symbols = package.resolve_symbols_with_jobs(&document, jobs)?;
    Ok((package, document, symbols))
}

/// Full document lowering hand-off: tags, generated timeline
/// classes, recorded linkage bindings, and the authored
/// `DocumentClass` override (when it differs from the derived
/// `<pkg>_fla.MainTimeline` the driver must compile instead).
pub struct LoweredDocument<'a> {
    pub tags: Vec<swf::Tag<'a>>,
    pub classes: TimelineClasses,
    pub bindings: Vec<(String, u16)>,
    pub authored_document_class: Option<String>,
}

/// Lower a document (with its package resolver) through a
/// `Lowerer` carrying the payload timeline generator (spec §4
/// steps 1–3), the package publish settings (so `publish_gate`
/// runs on this path too), and the authored-`DocumentClass`
/// override when present. `document_package` overrides the
/// package-derived `<pkg>_fla` name when the extracted path's
/// case differs from the authored stem (§8.3). Scripted
/// documents gate (`None`, generator declined) exactly as the
/// resolver-only path.
#[must_use]
pub fn lower_document_full<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a XflPackage,
    opts: &EmitOptions,
    document_package: Option<&str>,
) -> Option<LoweredDocument<'a>> {
    lower_document_full_report(document, symbols, package, opts, document_package).0
}

/// Like [`lower_document_full`], also returning the lowering
/// gate diagnostic (first font-resolution failure) when the
/// document gated.
#[must_use]
pub fn lower_document_full_report<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a XflPackage,
    opts: &EmitOptions,
    document_package: Option<&str>,
) -> (Option<LoweredDocument<'a>>, Option<String>) {
    let resolver: FileResolver<'a> = Box::new(move |name: &str| package.read(name).ok());
    let package_name = document_package
        .unwrap_or_else(|| package.document_package_name())
        .to_string();
    let settings = match package.parse_publish_settings() {
        Ok(settings) => settings,
        Err(error) => return (None, Some(error.to_string())),
    };
    let authored = settings
        .as_ref()
        .and_then(|s| s.active())
        .and_then(|p| p.flash.as_ref())
        .and_then(|f| f.document_class.clone());
    let derived = format!("{package_name}.MainTimeline");
    let authored_override = authored.filter(|qname| qname != &derived);
    let mut lowerer = Lowerer::new_with_resolver(symbols, Some(resolver))
        .with_timeline_generator(timeline_generator(opts.clone()))
        .with_document_package(package_name);
    if let Some(override_qname) = authored_override.clone() {
        lowerer = lowerer.with_authored_document_class(override_qname);
    }
    if let Some(settings) = settings {
        lowerer = lowerer.with_publish_settings(settings);
    }
    let Some(tags) = lowerer.document_tags(document) else {
        let reason = lowerer.gate_reason().map_or_else(
            || {
                "the document timeline could not be lowered (a library item, media file or \
                 timeline construct is unsupported; no finer diagnostic was recorded)"
                    .to_string()
            },
            str::to_string,
        );
        return (None, Some(reason));
    };
    (
        Some(LoweredDocument {
            tags,
            classes: lowerer.timeline_classes().to_vec(),
            bindings: lowerer.linkage_bindings().to_vec(),
            authored_document_class: authored_override,
        }),
        None,
    )
}

/// Lower a document (with its package resolver) through a
/// `Lowerer` carrying the payload timeline generator (spec §4
/// steps 1–3). `document_package` overrides the package-derived
/// `<pkg>_fla` name when the extracted path's case differs from
/// the authored stem (§8.3). Returns the document tags plus the
/// generated timeline classes; scripted documents gate (`None`,
/// generator declined) exactly as the resolver-only path.
#[must_use]
pub fn lower_document<'a>(
    document: &'a DomDocument,
    symbols: &'a [SymbolItem],
    package: &'a XflPackage,
    opts: &EmitOptions,
    document_package: Option<&str>,
) -> Option<(Vec<swf::Tag<'a>>, TimelineClasses)> {
    lower_document_full(document, symbols, package, opts, document_package)
        .map(|lowered| (lowered.tags, lowered.classes))
}
