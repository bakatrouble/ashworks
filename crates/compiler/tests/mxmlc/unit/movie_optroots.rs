//! Stage 5b SWF reachability-root extraction + closed-world
//! gate tests (`movie::optroots`): document class, `SymbolClass`,
//! `ExportAssets`, frame entries, combined set, and every
//! not-closed shape. See.

use ash_compiler::mxmlc::movie::optroots::{
    ClosedWorldShape, SwfReachabilityRoots, closed_world_roots,
};
use ash_compiler::mxmlc::staging::FrameEntry;
use ash_linker::RegistrationOutputs;
use ash_linker::movie::{FlexExport, FlexSymbol};

fn symbol(id: u16, class_name: &str) -> FlexSymbol {
    FlexSymbol {
        id,
        class_name: class_name.to_string(),
    }
}

fn export(id: u16, name: &str) -> FlexExport {
    FlexExport {
        id,
        name: name.to_string(),
    }
}

fn frame(classes: &[&str]) -> FrameEntry {
    FrameEntry {
        label: "extra".to_string(),
        classes: classes.iter().map(|c| (*c).to_string()).collect(),
    }
}

fn roots() -> SwfReachabilityRoots {
    SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame("pkg.Doc"),
        &[],
        &[],
        &[],
        &RegistrationOutputs::default(),
    )
}

#[test]
fn document_class_single_frame_and_preloaded_loader() {
    // Single frame: document = app class (dotted).
    assert_eq!(roots().document_class.as_deref(), Some("pkg.Doc"));
    // Preloaded: frame-1 root is the loader class.
    let preloaded = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::preloaded("pkg.App", "pkg.Loader1"),
        &[],
        &[],
        &[],
        &RegistrationOutputs::default(),
    );
    assert_eq!(preloaded.document_class.as_deref(), Some("pkg.Loader1"));
    // Colon spelling normalizes to the dotted SymbolClass form.
    let colon = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame("pkg:Doc"),
        &[],
        &[],
        &[],
        &RegistrationOutputs::default(),
    );
    assert_eq!(colon.document_class.as_deref(), Some("pkg.Doc"));
}

#[test]
fn document_class_registration_override_wins() {
    let registration = RegistrationOutputs {
        symbols: vec![symbol(7, "pkg.TimelineThing")],
        extra_abcs: vec![("pkg.TimelineThing".to_string(), Vec::new())],
        root_class: Some("pkg.RootDoc".to_string()),
    };
    let extracted = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame("pkg.App"),
        &[],
        &[],
        &[],
        &registration,
    );
    assert_eq!(extracted.document_class.as_deref(), Some("pkg.RootDoc"));
    assert_eq!(extracted.registration_symbols, vec!["pkg.TimelineThing"]);
}

#[test]
fn symbol_class_and_export_assets_extracted() {
    let extracted = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame("pkg.Doc"),
        &[
            symbol(1, "pkg.EmbeddedBitmap"),
            symbol(2, "mx.graphics:ShaderClass"),
        ],
        &[export(1, "pkg.EmbeddedBitmap"), export(3, "BusyCursor")],
        &[],
        &RegistrationOutputs::default(),
    );
    assert_eq!(
        extracted.symbol_classes,
        vec!["pkg.EmbeddedBitmap", "mx.graphics.ShaderClass"]
    );
    assert_eq!(
        extracted.export_assets,
        vec!["pkg.EmbeddedBitmap", "BusyCursor"]
    );
}

#[test]
fn frame_entries_extracted_dotted() {
    let extracted = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame("pkg.Doc"),
        &[],
        &[],
        &[frame(&["pkg.One", "pkg:Two"])],
        &RegistrationOutputs::default(),
    );
    assert_eq!(extracted.frame_classes, vec!["pkg.One", "pkg.Two"]);
}

#[test]
fn combined_roots_dedup_in_source_order() {
    let extracted = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame("pkg.Doc"),
        &[symbol(1, "pkg.Doc"), symbol(2, "pkg.Asset")],
        &[export(2, "pkg.Asset"), export(3, "pkg.Exported")],
        &[frame(&["pkg.FrameClass", "pkg.Doc"])],
        &RegistrationOutputs {
            symbols: vec![symbol(9, "pkg.Timeline")],
            extra_abcs: Vec::new(),
            root_class: None,
        },
    );
    assert_eq!(
        extracted.combined(),
        vec![
            "pkg.Doc",
            "pkg.Asset",
            "pkg.Exported",
            "pkg.FrameClass",
            "pkg.Timeline"
        ]
    );
}

#[test]
fn closed_world_single_unit_passes_combined_roots() {
    let decision = closed_world_roots(&roots(), &ClosedWorldShape::default());
    assert_eq!(
        decision,
        ash_abc_core::TreeShakeRoots::Closed(vec!["pkg.Doc".to_string()])
    );
}

#[test]
fn closed_world_blocks_each_open_shape() {
    use ash_abc_core::optimizer::reach::*;
    let cases: [(ClosedWorldShape, &str); 5] = [
        (
            ClosedWorldShape {
                rsl_present: true,
                ..ClosedWorldShape::default()
            },
            SKIP_NOT_CLOSED_RSL,
        ),
        (
            ClosedWorldShape {
                loader_present: true,
                ..ClosedWorldShape::default()
            },
            SKIP_NOT_CLOSED_LOADER,
        ),
        (
            ClosedWorldShape {
                registration_present: true,
                ..ClosedWorldShape::default()
            },
            SKIP_NOT_CLOSED_REGISTRATION,
        ),
        (
            ClosedWorldShape {
                extra_frames_present: true,
                ..ClosedWorldShape::default()
            },
            SKIP_NOT_CLOSED_EXTRA_FRAMES,
        ),
        (
            ClosedWorldShape {
                multiple_units: true,
                ..ClosedWorldShape::default()
            },
            SKIP_NOT_CLOSED_MULTI_UNIT,
        ),
    ];
    for (shape, reason) in cases {
        assert_eq!(
            closed_world_roots(&roots(), &shape),
            ash_abc_core::TreeShakeRoots::NotClosed(reason),
            "shape {shape:?}"
        );
    }
}

#[test]
fn closed_world_precedence_and_no_document() {
    use ash_abc_core::optimizer::reach::*;
    // RSL outranks loader/multi-unit; loader outranks multiple.
    let shape = ClosedWorldShape {
        rsl_present: true,
        loader_present: true,
        multiple_units: true,
        ..ClosedWorldShape::default()
    };
    assert_eq!(
        closed_world_roots(&roots(), &shape),
        ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_RSL)
    );
    let shape = ClosedWorldShape {
        loader_present: true,
        multiple_units: true,
        ..ClosedWorldShape::default()
    };
    assert_eq!(
        closed_world_roots(&roots(), &shape),
        ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_LOADER)
    );
    // No document class (empty app name): never Closed.
    let no_doc = SwfReachabilityRoots::from_movie(
        &ash_linker::FlexBootstrap::single_frame(""),
        &[symbol(1, "pkg.Asset")],
        &[],
        &[],
        &RegistrationOutputs::default(),
    );
    assert_eq!(no_doc.document_class, None);
    assert_eq!(
        closed_world_roots(&no_doc, &ClosedWorldShape::default()),
        ash_abc_core::TreeShakeRoots::NotClosed(SKIP_NOT_CLOSED_NO_DOCUMENT)
    );
}
