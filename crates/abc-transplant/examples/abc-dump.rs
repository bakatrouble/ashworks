// SPDX-License-Identifier: LGPL-3.0-or-later
//! Symbolic dump of one DoABC2 tag: `abc-dump SWF --tag NAME`.
use abc_transplant::dump::dump_abc;
use abc_transplant::splice::{parse_abc, parse_swf, split_doabc2, TAG_DO_ABC2};
use clap::Parser;

/// Dump one DoABC2 tag as stable symbolic text.
#[derive(Parser)]
struct Cli {
    /// SWF file to read.
    swf: String,
    /// DoABC2 tag name (e.g. frame1).
    #[arg(long, value_name = "NAME")]
    tag: String,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli.swf, &cli.tag) {
        eprintln!("error: {e}");
        std::process::exit(2);
    }
}

fn run(swf_path: &str, tag: &str) -> Result<(), String> {
    let data = std::fs::read(swf_path).map_err(|e| format!("read {swf_path}: {e}"))?;
    let sw = parse_swf(&data).map_err(|e| e.to_string())?;
    for i in 0..sw.len() {
        let t = sw.tag(i);
        if t.code != TAG_DO_ABC2 {
            continue;
        }
        let (flags, name, range) = split_doabc2(t.payload).map_err(|e| e.to_string())?;
        let _ = flags;
        if name == tag.as_bytes() {
            let abc = parse_abc(&t.payload[range]).map_err(|e| e.to_string())?;
            print!("{}", dump_abc(&abc));
            return Ok(());
        }
    }
    Err(format!("no DoABC2 tag named {tag}"))
}
