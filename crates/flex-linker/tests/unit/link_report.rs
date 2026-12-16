//! Link-report rendering tests.
use flex_linker::link_report::{
    LinkReport, ReportFidelity, ReportScript, canonicalize_link_report, escape_xml,
    first_divergence, fold_qname, is_reportable_dep, normalize_link_report, qualify_bare_id,
    render_link_report, report_def_name, resolve_bare_pair, split_inheritance,
};

fn sample_report() -> LinkReport {
    LinkReport {
        scripts: vec![
            ReportScript {
                name: "b.as".to_string(),
                modtime: 123,
                size: 10,
                optimized_size: 10,
                defs: vec!["b".to_string()],
                pres: vec!["Object".to_string()],
                deps: vec!["AS3".to_string(), "flash.display.*".to_string()],
            },
            ReportScript {
                name: "a.as".to_string(),
                modtime: 0,
                size: 5,
                optimized_size: 5,
                defs: vec!["a".to_string()],
                pres: vec![],
                deps: vec![],
            },
        ],
        externals: vec!["Object".to_string(), "flash.display.*".to_string()],
        missing: vec![],
    }
}

#[test]
fn render_carries_sample_report_content() {
    // Content, not dump bytes: scripts sorted, `*` specs dropped,
    // every id/field present once under its element kind.
    let text = render_link_report(&sample_report());
    let ids = |kind: &str| -> Vec<String> {
        text.lines()
            .filter_map(|l| l.trim().strip_prefix(&format!("<{kind} id=\"")))
            .map(|rest| rest.split('"').next().expect("id attr").to_string())
            .collect()
    };
    assert_eq!(ids("def"), ["a", "b"]);
    assert_eq!(ids("pre"), ["Object"]);
    assert_eq!(ids("dep"), ["AS3"]);
    assert_eq!(ids("ext"), ["Object"]);
    assert!(ids("missing").is_empty(), "{text}");
    for needle in [
        "<script name=\"a.as\" mod=\"0\" size=\"5\" optimizedsize=\"5\">",
        "<script name=\"b.as\" mod=\"123\" size=\"10\" optimizedsize=\"10\">",
    ] {
        assert!(text.contains(needle), "missing {needle} in:\n{text}");
    }
    let pos = |needle: &str| text.find(needle).expect("present");
    assert!(pos("name=\"a.as\"") < pos("name=\"b.as\""), "{text}");
    assert!(!text.contains("flash.display:*"), "{text}");
    // Negative: an extra external changes the rendered content set.
    let mut grown = sample_report();
    grown.externals.push("Error".to_string());
    let other = render_link_report(&grown);
    assert_ne!(text, other);
    assert!(other.contains("<ext id=\"Error\" />"), "{other}");
}

#[test]
fn escape_xml_covers_attributes() {
    assert_eq!(
        escape_xml("a&b<\"c\">'d'"),
        "a&amp;b&lt;&quot;c&quot;&gt;&apos;d&apos;"
    );
    let report = LinkReport {
        scripts: vec![ReportScript {
            name: "x".to_string(),
            modtime: 0,
            size: 1,
            optimized_size: 1,
            defs: vec!["a&b".to_string()],
            pres: vec![],
            deps: vec![],
        }],
        externals: vec![],
        missing: vec![],
    };
    let text = render_link_report(&report);
    assert!(text.contains("<def id=\"a&amp;b\" />"), "{text}");
    // Escaped output parses back to raw id; literal escaped spelling must not.
    assert_eq!(first_divergence(&text, &text, ReportFidelity::Exact), None);
    let literal = LinkReport {
        scripts: vec![ReportScript {
            name: "x".to_string(),
            modtime: 0,
            size: 1,
            optimized_size: 1,
            defs: vec!["a&amp;b".to_string()],
            pres: vec![],
            deps: vec![],
        }],
        externals: vec![],
        missing: vec![],
    };
    let literal_text = render_link_report(&literal);
    assert!(
        first_divergence(&text, &literal_text, ReportFidelity::Exact).is_some(),
        "escaped spelling must not compare equal to the raw id"
    );
}

#[test]
fn normalize_masks_paths_and_mod() {
    let text = normalize_link_report(
        "<script name=\"/fh/libs/f.swc(mx.A)\" mod=\"1510610797727\" size=\"3\" />\r\n  \n",
        "/fh",
        "/work",
    );
    // SWC locations reduce to basenames (FLEX-8), flex_home mask no
    // longer applies inside script names.
    assert!(text.contains("name=\"f.swc(mx.A)\""), "{text}");
    assert!(text.contains("mod=\"<MOD>\""), "{text}");
    assert!(!text.contains('\r'), "{text}");
}

#[test]
fn canonicalize_sorts_dep_runs_and_script_blocks() {
    let text = "<report>\n  <scripts>\n    <script name=\"b\" mod=\"<MOD>\" size=\"1\" optimizedsize=\"1\">\n      <dep id=\"z\" />\n      <dep id=\"a\" />\n    </script>\n    <script name=\"a\" mod=\"<MOD>\" size=\"1\" optimizedsize=\"1\">\n    </script>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n";
    let canon = canonicalize_link_report(text, "", "");
    let a = canon.find("name=\"a\"").unwrap();
    let b = canon.find("name=\"b\"").unwrap();
    assert!(a < b, "{canon}");
    let da = canon.find("<dep id=\"a\"").unwrap();
    let dz = canon.find("<dep id=\"z\"").unwrap();
    assert!(da < dz, "{canon}");
}

#[test]
fn first_divergence_pinpoints_script_deps() {
    let want = "<report>\n  <scripts>\n    <script name=\"a\" mod=\"<MOD>\" size=\"1\" optimizedsize=\"1\">\n      <def id=\"a\" />\n      <dep id=\"x\" />\n    </script>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n";
    let got = "<report>\n  <scripts>\n    <script name=\"a\" mod=\"<MOD>\" size=\"1\" optimizedsize=\"1\">\n      <def id=\"a\" />\n      <dep id=\"y\" />\n    </script>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n";
    let div = first_divergence(want, got, ReportFidelity::Structural).expect("must diverge");
    assert!(div.contains("\"a\"") && div.contains("deps"), "{div}");
    assert!(first_divergence(want, want, ReportFidelity::Exact).is_none());
}

#[test]
fn structural_tolerates_only_optimizedsize() {
    // `optimizedsize` alone may differ structurally; `size` must match.
    let base = "<report>\n  <scripts>\n    <script name=\"a\" mod=\"<MOD>\" size=\"100\" optimizedsize=\"80\">\n      <def id=\"a\" />\n    </script>\n  </scripts>\n  <external-defs>\n  </external-defs>\n</report>\n";
    let opt_only = base.replace("optimizedsize=\"80\"", "optimizedsize=\"100\"");
    assert!(first_divergence(base, &opt_only, ReportFidelity::Structural).is_none());
    assert!(first_divergence(base, &opt_only, ReportFidelity::Exact).is_some());
    let size_diff = base
        .replace("size=\"100\"", "size=\"120\"")
        .replace("optimizedsize=\"80\"", "optimizedsize=\"120\"");
    assert!(first_divergence(base, &size_diff, ReportFidelity::Structural).is_some());
}

#[test]
fn invalid_xml_surfaces_as_divergence_not_panic() {
    let div = first_divergence("not xml <", "not xml <", ReportFidelity::Exact);
    assert!(div.is_some(), "unparseable input must diverge, not match");
}

#[test]
fn fold_qname_uses_canonical_colon_form() {
    // Colon form is canonical id shared by catalog/ABC sources (matching).
    assert_eq!(fold_qname("flash.display.Sprite"), "flash.display:Sprite");
    assert_eq!(
        fold_qname("mx.preloaders.DownloadProgressBar"),
        "mx.preloaders:DownloadProgressBar"
    );
    assert_eq!(fold_qname("flash.display:Sprite"), "flash.display:Sprite");
    assert_eq!(fold_qname("__AS3__.vec:Vector"), "__AS3__.vec:Vector");
    assert_eq!(fold_qname("AS3"), "AS3");
}

#[test]
fn split_inheritance_recovers_preloader_shape() {
    use std::collections::HashSet;
    // BasicTestsPreloader deps: bare base + imports.
    let deps = [
        "DownloadProgressBar".to_string(),
        "flash.system.ApplicationDomain".to_string(),
        "mx.preloaders.DownloadProgressBar".to_string(),
    ];
    let linked: HashSet<String> = ["mx.preloaders:DownloadProgressBar".to_string()]
        .into_iter()
        .collect();
    let is_extern = |id: &str| id.starts_with("flash.");
    let (pres, rest) = split_inheritance(&deps, &linked, &is_extern);
    assert_eq!(pres, vec!["mx.preloaders:DownloadProgressBar".to_string()]);
    assert_eq!(rest, vec!["flash.system:ApplicationDomain".to_string()]);
}

#[test]
fn split_inheritance_pairs_through_wildcards() {
    use std::collections::HashSet;
    // basicLoader: bare base + wildcard import only.
    let deps = ["MovieClip".to_string(), "flash.display.*".to_string()];
    let linked: HashSet<String> = HashSet::new();
    let is_extern = |id: &str| id.starts_with("flash.");
    let (pres, rest) = split_inheritance(&deps, &linked, &is_extern);
    assert_eq!(pres, vec!["flash.display:MovieClip".to_string()]);
    // Pairing wildcard consumed; unpaired stays for caller's filter.
    assert!(rest.is_empty(), "{rest:?}");
}

#[test]
fn reportable_dep_prunes_dead_libraries_keeps_bundles() {
    use std::collections::HashSet;
    let linked: HashSet<String> = ["spark.components:VideoDisplay".to_string()]
        .into_iter()
        .collect();
    let is_extern = |id: &str| id.starts_with("flash.");
    // Dead-library edge (osmf.swc absent) appears in no report slot.
    assert!(!is_reportable_dep(
        "org.osmf.media:MediaPlayer",
        &linked,
        &is_extern
    ));
    assert!(is_reportable_dep(
        "flash.display:Sprite",
        &linked,
        &is_extern
    ));
    assert!(is_reportable_dep(
        "spark.components:VideoDisplay",
        &linked,
        &is_extern
    ));
    // Resource-bundle edges kept before RB scripts link: real edges.
    assert!(is_reportable_dep(
        "en_US$osmf_properties",
        &linked,
        &is_extern
    ));
}

#[test]
fn canonicalize_sorts_pre_and_ext_runs_too() {
    let text = "<report>\n  <scripts>\n    <script name=\"a\" mod=\"<MOD>\" size=\"1\" optimizedsize=\"1\">\n      <pre id=\"z\" />\n      <pre id=\"a\" />\n      <dep id=\"y\" />\n      <dep id=\"b\" />\n    </script>\n  </scripts>\n  <external-defs>\n    <ext id=\"z\" />\n    <ext id=\"a\" />\n  </external-defs>\n</report>\n";
    let canon = canonicalize_link_report(text, "", "");
    let pa = canon.find("<pre id=\"a\"").unwrap();
    let pz = canon.find("<pre id=\"z\"").unwrap();
    assert!(pa < pz, "{canon}");
    let da = canon.find("<dep id=\"b\"").unwrap();
    let dy = canon.find("<dep id=\"y\"").unwrap();
    assert!(da < dy, "{canon}");
    let ea = canon.find("<ext id=\"a\"").unwrap();
    let ez = canon.find("<ext id=\"z\"").unwrap();
    assert!(ea < ez, "{canon}");
}

#[test]
fn resolve_bare_pair_prefers_explicit_imports() {
    use std::collections::HashSet;
    let linked: HashSet<String> = HashSet::new();
    // Strict extern test: only genuinely known ids resolve.
    let is_extern = |id: &str| id == "flash.display:Sprite" || id == "flash.text:TextField";
    let candidates = [
        "flash.text.*".to_string(),
        "flash.display.Sprite".to_string(),
        "Sprite".to_string(),
    ];
    assert_eq!(
        resolve_bare_pair("Sprite", &candidates, &linked, &is_extern),
        Some((
            "flash.display.Sprite".to_string(),
            "flash.display:Sprite".to_string()
        ))
    );
    // Wildcard-derived qualification resolves through externs.
    assert_eq!(
        resolve_bare_pair("TextField", &candidates, &linked, &is_extern),
        Some((
            "flash.text.*".to_string(),
            "flash.text:TextField".to_string()
        ))
    );
    // Nothing resolving → None, never an invented edge.
    assert_eq!(
        resolve_bare_pair("Nope", &candidates, &linked, &is_extern),
        None
    );
}

#[test]
fn qualify_bare_id_prefers_unique_linked_match() {
    use std::collections::HashSet;
    let linked: HashSet<String> = [
        "mx.styles:IStyleModule".to_string(),
        "mx.modules:ModuleBase".to_string(),
        "flash.display:Sprite".to_string(),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        qualify_bare_id("IStyleModule", &linked),
        "mx.styles:IStyleModule"
    );
    assert_eq!(
        qualify_bare_id("ModuleBase", &linked),
        "mx.modules:ModuleBase"
    );
    // Qualified and `$` ids pass through; unknown bare ids stay bare.
    assert_eq!(
        qualify_bare_id("flash.display:Sprite", &linked),
        "flash.display:Sprite"
    );
    assert_eq!(qualify_bare_id("Nope", &linked), "Nope");
    assert_eq!(
        qualify_bare_id("en_US$core_properties", &linked),
        "en_US$core_properties"
    );
    // Ambiguous bare ids stay bare rather than inventing an edge.
    let mut ambiguous = linked.clone();
    ambiguous.insert("other.pkg:IStyleModule".to_string());
    assert_eq!(qualify_bare_id("IStyleModule", &ambiguous), "IStyleModule");
}

#[test]
fn report_def_name_repairs_css_and_staging_packages() {
    // CSS modules: `<Base>_StyleModule` → `<Base>`.
    assert_eq!(
        report_def_name("/work/BasicTests.css", "BasicTests_StyleModule"),
        "BasicTests"
    );
    // Staged MXML: `tmp.…:Foo` → `Foo` (reference default package).
    assert_eq!(
        report_def_name(
            "/tmp/mxmlc-lr-parity-x-1/HelloWorld.mxml",
            "tmp.mxmlc_lr_parity_x_1.HelloWorld"
        ),
        "HelloWorld"
    );
    // A real declared package is never stripped; it prints `pkg:Name`.
    assert_eq!(report_def_name("/src/comps/W.mxml", "comps.W"), "comps:W");
    assert_eq!(report_def_name("/work/BasicTests.css", "Other"), "Other");
    assert_eq!(report_def_name("Main.as", "Main"), "Main");
}

/// Whole-directory-path package = absolute-path fallback, printed bare
/// (default package) — for ANY root, not just `tmp`, and with Windows
/// separators too (driver normalizes `\` to `/`).
#[test]
fn report_def_name_strips_full_source_path_package_for_any_root() {
    assert_eq!(
        report_def_name("/scratch/run-7/Widget.mxml", "scratch.run_7.Widget"),
        "Widget"
    );
    assert_eq!(
        report_def_name(
            "/var/build/classes/comp/App.mxml",
            "var.build.classes.comp.App"
        ),
        "App"
    );
    assert_eq!(
        report_def_name("/opt/stage/pkg/Main.as", "opt.stage.pkg.Main"),
        "Main"
    );
    // Same rule with Windows separators.
    assert_eq!(
        report_def_name(r"C:\stage\run1\App.mxml", "C_.stage.run1.App"),
        "App"
    );
}

/// Guard: relative paths are already under a source root, so their
/// directory is a genuine package and is never stripped.
#[test]
fn report_def_name_keeps_relative_source_path_package() {
    assert_eq!(
        report_def_name("fxg/views/x0.fxg", "fxg.views.x0"),
        "fxg.views:x0"
    );
    assert_eq!(
        report_def_name("./fxg/views/x0.fxg", "fxg.views.x0"),
        "fxg.views:x0"
    );
}

/// Guard: partial-directory package is real; keep `pkg:Name`, never strip.
#[test]
fn report_def_name_keeps_declared_package_that_is_not_full_source_path() {
    assert_eq!(
        report_def_name("/home/user/proj/src/main/App.as", "main.App"),
        "main:App"
    );
    assert_eq!(report_def_name("/src/comps/W.mxml", "comps.W"), "comps:W");
    // Bare ids and `$` resource-bundle ids pass through unchanged.
    assert_eq!(report_def_name("Main.as", "Main"), "Main");
    assert_eq!(
        report_def_name("/work/x.mxml", "en_US$core_properties"),
        "en_US$core_properties"
    );
}
