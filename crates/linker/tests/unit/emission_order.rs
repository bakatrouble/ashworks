//! `emission_order` queue discipline (synthetic graph): mirrors Java
//! `DependencyWalker.traverse` — FIFO seeds resolved up front, pop
//! runs a prerequisite DFS (post-order visit), `di` deps discovered
//! during the DFS enqueue *behind* the remaining seeds, visited state
//! shared across frames. Measured against `DependencyWalker.java`
//! (queue `add` at visit, `removeFirst` per pop).

use flex_linker::{EmitNode, FrameworkScript, LinkUnit, emission_order};

fn unit(name: &str, defs: &[&str]) -> LinkUnit {
    LinkUnit::new(name, defs, Vec::new(), false)
}

fn with_edges(mut unit: LinkUnit, inherits: &[&str], refs: &[(&str, &str)]) -> LinkUnit {
    unit.inherits = inherits
        .iter()
        .map(|name| flex_ids::QName::parse_any(name))
        .collect();
    unit.references = refs
        .iter()
        .map(|(r, _)| flex_ids::QName::parse_any(r))
        .collect();
    unit.dep_kinds = refs
        .iter()
        .map(|(_, k)| flex_ids::DepKinds::from_codes(k))
        .collect();
    unit
}

#[test]
fn deferred_deps_enqueue_behind_remaining_seeds() {
    // Seeds [A, B]; A -(pi)-> P -(e)-> X; A -(e)-> Y.
    // Java: pop A, DFS visits P (enqueues X behind seed B), visits A
    // (enqueues Y), pop B, pop X, pop Y => [P, A, B, X, Y]. Draining
    // discovered deps before the next seed would give [P, A, X, Y, B].
    let units = vec![
        with_edges(unit("A.as", &["A"]), &["P"], &[("Y", "e")]),
        with_edges(unit("P.as", &["P"]), &[], &[("X", "e")]),
        unit("B.as", &["B"]),
        unit("X.as", &["X"]),
        unit("Y.as", &["Y"]),
    ];
    let seeds: Vec<String> = ["A", "B"]
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let (loader, app) = emission_order(&units, &[], &[], &seeds);
    assert!(loader.is_empty());
    assert_eq!(
        app,
        [
            EmitNode::Unit(1),
            EmitNode::Unit(0),
            EmitNode::Unit(2),
            EmitNode::Unit(3),
            EmitNode::Unit(4)
        ]
    );
}

/// Batch 1 (`plan-parity-phaseout.md`): prerequisites are visited in
/// recorded order (prereq-first post-order preserved), and deps
/// enqueue in recorded order — no hash-bucket tiebreak.
#[test]
fn prerequisites_and_deps_follow_recorded_order() {
    let units = vec![
        with_edges(
            unit("A.as", &["A"]),
            &["P2", "P1"],
            &[("Y", "e"), ("X", "e")],
        ),
        unit("P1.as", &["P1"]),
        unit("P2.as", &["P2"]),
        unit("X.as", &["X"]),
        unit("Y.as", &["Y"]),
    ];
    let seeds: Vec<String> = ["A"].iter().map(std::string::ToString::to_string).collect();
    let (loader, app) = emission_order(&units, &[], &[], &seeds);
    assert!(loader.is_empty());
    // DFS over pres in recorded order: P2, then P1, then A; A's deps
    // enqueue Y then X in recorded order.
    assert_eq!(
        app,
        [
            EmitNode::Unit(2),
            EmitNode::Unit(1),
            EmitNode::Unit(0),
            EmitNode::Unit(4),
            EmitNode::Unit(3),
        ]
    );
}

/// Recorded walk over a `_Styles`-shaped unit whose dependency
/// set holds 51 names (46 fillers + the five `spark-hello-world`
/// cursor embed classes): embed units enqueue in harvest order
/// (the order the reference's bucket walk incidentally permuted
/// is not reproduced — define order is not observable).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "synthetic graph fixture mirrors the Java queue discipline step by step"
)]
fn styles_deps_enqueue_embed_units_in_recorded_order() {
    const EMBEDS: [(&str, &str); 5] = [
        (
            "BusyCursor",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_BusyCursor_827079503",
        ),
        (
            "DragCopy",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragCopy_1145258937",
        ),
        (
            "DragLink",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragLink_1145520942",
        ),
        (
            "DragMove",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragMove_1145546517",
        ),
        (
            "DragReject",
            "_class_embed_css_Assets_swf_298482229_mx_skins_cursor_DragReject_341993597",
        ),
    ];
    let mut styles_refs: Vec<flex_ids::QName> = (0..46)
        .map(|i| flex_ids::QName::parse_any(&format!("dep{i}")))
        .collect();
    styles_refs.extend(
        EMBEDS
            .iter()
            .map(|(_, class)| flex_ids::QName::parse_any(class)),
    );
    let mut styles = unit("_App_Styles.as", &["_App_Styles"]);
    styles.references = styles_refs;
    let mut units = vec![
        with_edges(unit("App.as", &["App"]), &[], &[("_App_Styles", "e")]),
        styles,
    ];
    for (_, class) in &EMBEDS {
        units.push(with_edges(
            unit(&format!("{class}.as"), &[class]),
            &["mx.core.SpriteAsset"],
            &[],
        ));
    }
    let framework = vec![FrameworkScript {
        script_name: "mx/core/SpriteAsset".to_string(),
        swc_location: "spriteasset.swc".to_string(),
        linkage: flex_swc::Linkage::Library,
        defs: vec!["mx.core:SpriteAsset".to_string()],
        deps: Vec::new(),
        abc: Vec::new(),
        pres: Vec::new(),
        deps_insertion: Vec::new(),
        library_metadata: Vec::new(),
    }];
    let seeds: Vec<String> = ["App"]
        .iter()
        .map(std::string::ToString::to_string)
        .collect();

    let embed_units: [usize; 5] = [2, 3, 4, 5, 6];
    let (loader, app) = emission_order(&units, &framework, &[], &seeds);
    assert!(loader.is_empty());
    // Recorded harvest order: App, Styles, then the embed units
    // in EMBEDS order (BusyCursor, DragCopy, DragLink, DragMove,
    // DragReject); the SpriteAsset prerequisite visits first.
    assert_eq!(
        app,
        [
            EmitNode::Unit(0),
            EmitNode::Unit(1),
            EmitNode::Framework(0),
            EmitNode::Unit(2),
            EmitNode::Unit(3),
            EmitNode::Unit(4),
            EmitNode::Unit(5),
            EmitNode::Unit(6),
        ]
    );
    let recorded_order: Vec<usize> = app
        .iter()
        .filter_map(|node| match node {
            EmitNode::Unit(i) if embed_units.contains(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(
        recorded_order,
        [2, 3, 4, 5, 6],
        "embed units visited in recorded harvest order"
    );
    // The SpriteAsset prerequisite script is visited before the
    // first embed unit (post-order DFS).
    let sprite_at = app
        .iter()
        .position(|n| *n == EmitNode::Framework(0))
        .expect("SpriteAsset script visited");
    let first_embed_at = app
        .iter()
        .position(|n| *n == EmitNode::Unit(2))
        .expect("embed unit visited");
    assert!(sprite_at < first_embed_at);

    // Recorded walk: harvest order BusyCursor, DragCopy, DragLink,
    // DragMove, DragReject (the phaseout order `emission_order`
    // keeps for the ABC merge).
    let (_, recorded) = emission_order(&units, &framework, &[], &seeds);
    let recorded_order: Vec<usize> = recorded
        .iter()
        .filter_map(|node| match node {
            EmitNode::Unit(i) if embed_units.contains(i) => Some(*i),
            _ => None,
        })
        .collect();
    assert_eq!(recorded_order, [2, 3, 4, 5, 6]);
}

#[test]
fn visited_state_is_shared_across_frames() {
    // Loader frame consumes L; the app frame's prerequisite DFS over
    // A -> L must not re-emit it.
    let units = vec![
        with_edges(unit("A.as", &["A"]), &["L"], &[]),
        unit("L.as", &["L"]),
    ];
    let loader_seeds: Vec<String> = ["L"].iter().map(std::string::ToString::to_string).collect();
    let app_seeds: Vec<String> = ["A"].iter().map(std::string::ToString::to_string).collect();
    let (loader, app) = emission_order(&units, &[], &loader_seeds, &app_seeds);
    assert_eq!(loader, [EmitNode::Unit(1)]);
    assert_eq!(app, [EmitNode::Unit(0)]);
}
