//! Live reference-parity test: re-run the blessed SDK (Java) and compare.
//!
//! Opt-in. The stored artifacts under `tests/blessed/` are the golden
//! results, generated once; default runs do not invoke Java. Set
//! `GOLDEN_LIVE_REFERENCE=1` (with `FLEX_HOME`) to recompile every case.

use golden_harness::corpus::{corpus, sdk_src_dir, workspace_root};
use golden_harness::normalize::NormRoots;
use golden_harness::reference::{
    blessed_mxmlc, compare_case, require_reference, run_reference, virtual_workdir,
};

#[test]
fn reference_parity_all_cases() {
    if std::env::var("GOLDEN_LIVE_REFERENCE").as_deref() != Ok("1") {
        println!(
            "SKIP: live reference compare is opt-in (GOLDEN_LIVE_REFERENCE=1); stored goldens used"
        );
        return;
    }
    let Some(mxmlc) = blessed_mxmlc() else {
        assert!(
            !require_reference(),
            "GOLDEN_REQUIRE_REFERENCE=1 but $FLEX_HOME/bin/mxmlc is missing"
        );
        println!("SKIP: $FLEX_HOME/bin/mxmlc not provisioned; reference-compare skipped");
        return;
    };
    let flex_home = std::env::var("FLEX_HOME").expect("FLEX_HOME set (blessed_mxmlc found it)");
    let scratch = std::env::temp_dir().join(format!("golden-verify-{}", std::process::id()));
    let mut failures: Vec<String> = Vec::new();
    let mut checked = 0;
    for case in corpus() {
        let src = sdk_src_dir().join(case.src);
        let workdir = scratch.join(case.name);
        let live = run_reference(&mxmlc, &flex_home, &src, &workdir).expect("run blessed mxmlc");
        // Keep the live artifacts when asked, so a refresh can be diffed
        // against the stored goldens before anything is overwritten.
        if let Ok(save) = std::env::var("GOLDEN_SAVE_DIR") {
            let out = std::path::Path::new(&save).join(case.name);
            std::fs::create_dir_all(&out).expect("create golden save dir");
            std::fs::write(out.join("stdout.txt"), &live.stdout).expect("write stdout");
            std::fs::write(out.join("stderr.txt"), &live.stderr).expect("write stderr");
            if let Some(bytes) = &live.link_report {
                std::fs::write(out.join("link-report.xml"), bytes).expect("write link-report");
            }
            if let Some(bytes) = &live.swf {
                std::fs::write(out.join("output.swf"), bytes).expect("write swf");
            }
        }
        let roots = NormRoots {
            flex_home: flex_home.clone(),
            workdir: virtual_workdir().to_string_lossy().into_owned(),
            workspace: workspace_root().to_string_lossy().into_owned(),
        };
        checked += 1;
        let problems = compare_case(&case, &live, &roots);
        if problems.is_empty() {
            continue;
        }
        // Rare reference nondeterminism beyond canonicalization (~1% of
        // runs, uncharacterized third class; the collector needs the same
        // concordance logic): one retry, pass if either run matches.
        let retry_dir = scratch.join(format!("{}-retry", case.name));
        let retry =
            run_reference(&mxmlc, &flex_home, &src, &retry_dir).expect("retry blessed mxmlc");
        let retry_roots = NormRoots {
            flex_home: flex_home.clone(),
            workdir: virtual_workdir().to_string_lossy().into_owned(),
            workspace: workspace_root().to_string_lossy().into_owned(),
        };
        let retry_problems = compare_case(&case, &retry, &retry_roots);
        if retry_problems.is_empty() {
            println!(
                "FLAKE-RETRY pass {} (first run differed: {})",
                case.name,
                problems.join("; ")
            );
        } else {
            for p in problems {
                failures.push(format!("{}: {p}", case.name));
            }
            for p in retry_problems {
                failures.push(format!("{}-retry: {p}", case.name));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(
        failures.is_empty(),
        "reference parity failed ({checked} cases):\n{}",
        failures.join("\n")
    );
}
