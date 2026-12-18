//! FLEX-256 `--deobfuscate` CLI flag tests
//! (split from `main` for the layout gate).

use std::process::ExitCode;

use super::{run, write_swf};
use crate::fixtures::{swf_with_abc, temp_dir};

#[test]
fn deobfuscate_bogus_level_exits_two() {
    let dir = temp_dir("deobf-bogus");
    let path = write_swf(&dir, "clip.swf", &swf_with_abc(false));
    let (code, _stdout, stderr) = run(&[
        "decompile",
        &path.display().to_string(),
        "--output",
        &dir.join("out").display().to_string(),
        "--deobfuscate=bogus",
    ]);
    assert_eq!(code, ExitCode::from(2), "stderr: {stderr}");
    assert!(stderr.contains("invalid deobfuscation level"), "{stderr:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deobfuscate_flag_off_output_identical_on_clean_fixture() {
    // Clean fixture bodies carry no traps, so flag-on
    // export must be byte-identical to flag-off.
    let dir = temp_dir("deobf-off-eq-on");
    let path = write_swf(&dir, "clip.swf", &swf_with_abc(false));
    let read_scripts = |out: &std::path::Path| -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        let mut stack = vec![out.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).expect("read_dir") {
                let entry = entry.expect("entry");
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    files.push((
                        p.strip_prefix(out).expect("strip").display().to_string(),
                        std::fs::read(&p).expect("read file"),
                    ));
                }
            }
        }
        files.sort();
        files
    };
    let mut runs = Vec::new();
    for (tag, extra) in [
        ("off", Vec::new()),
        ("bare", vec!["--deobfuscate"]),
        ("dead", vec!["--deobfuscate=remove-dead-code"]),
        ("traps", vec!["--deobfuscate=remove-traps"]),
    ] {
        let out = dir.join(tag);
        let mut args = vec![
            "export-as3".to_string(),
            path.display().to_string(),
            "--output".to_string(),
            out.display().to_string(),
        ];
        args.extend(extra.iter().map(|s| (*s).to_string()));
        let owned: Vec<String> = args;
        let mut stdout = String::new();
        let mut stderr = String::new();
        let code = ffdec_cli::run(&owned, &mut stdout, &mut stderr);
        assert_eq!(code, ExitCode::SUCCESS, "{tag} stderr: {stderr}");
        runs.push((tag, read_scripts(&out)));
    }
    let baseline = &runs[0].1;
    for (tag, files) in &runs[1..] {
        assert_eq!(
            files, baseline,
            "{tag} export must be byte-identical to flag-off on a clean fixture"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
