//! CLI: `abc-verify <file.swf>...` — 0 clean, 1 findings, 2 error.

use abc_verify::{Args, verify_swf_file};
use clap::Parser as _;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // No files (the only reachable clap failure: every token is a file
    // by `allow_hyphen_values`): keep the pre-clap line.
    let Ok(parsed) = Args::try_parse_from(std::iter::once("abc-verify".to_string()).chain(argv))
    else {
        eprintln!("usage: abc-verify <file.swf>...");
        std::process::exit(2);
    };
    let mut total = 0usize;
    for path in &parsed.files {
        match verify_swf_file(path) {
            Ok(findings) => {
                for f in &findings {
                    println!(
                        "{}: unit {} tag {}: {} — {}",
                        path.display(),
                        f.unit,
                        f.tag,
                        f.check,
                        f.detail
                    );
                }
                total += findings.len();
            }
            Err(error) => {
                eprintln!("{}: {error}", path.display());
                std::process::exit(2);
            }
        }
    }
    println!("findings: {total}");
    if total > 0 {
        std::process::exit(1);
    }
}
