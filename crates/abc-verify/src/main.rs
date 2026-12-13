//! CLI: `abc-verify <file.swf>...` — 0 clean, 1 findings, 2 error.

use std::path::Path;

use abc_verify::verify_swf_file;

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: abc-verify <file.swf>...");
        std::process::exit(2);
    }
    let mut total = 0usize;
    for path in paths {
        match verify_swf_file(Path::new(&path)) {
            Ok(findings) => {
                for f in &findings {
                    println!(
                        "{path}: unit {} tag {}: {} — {}",
                        f.unit, f.tag, f.check, f.detail
                    );
                }
                total += findings.len();
            }
            Err(error) => {
                eprintln!("{path}: {error}");
                std::process::exit(2);
            }
        }
    }
    println!("findings: {total}");
    if total > 0 {
        std::process::exit(1);
    }
}
