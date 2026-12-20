//! Emit one ABC image per input file (single `.as`/MXML, or several `.as`
//! files sharing one index with `--multi`).
//!
//! Run with:
//! `cargo run -q -p ash-abc-emit --example abc_emit_file -- <src.as> <out.abc>`
//! `cargo run -q -p ash-abc-emit --example abc_emit_file -- --multi <outdir> <a.as> [<b.as> ...]`
//!
//! Prints `methods classes scripts bodies pool_entries bytes` to stdout
//! (one line per emitted ABC).

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--multi") {
        if args.len() < 5 {
            eprintln!("usage: abc_emit_file --multi <outdir> <a.as> [<b.as> ...]");
            std::process::exit(2);
        }
        let outdir = &args[2];
        let mut progs = Vec::new();
        for path in &args[3..] {
            let src = read_source(path);
            progs.push(parse_source(path, &src));
        }
        // Shared index across all inputs (cross-file inheritance), one ABC
        // per input (mirrors one DoAbc tag per file).
        for (i, path) in args[3..].iter().enumerate() {
            let mut em = ash_abc_emit::emitter::Emitter::new();
            // Probe oracles are `-optimize=false` SDK output, which keeps
            // `MethodInfo` debug names and parameter names.
            em.set_debug(true);
            for p in &progs {
                em.index_program(p);
            }
            let mut stats = em.emit_indexed(&progs[i]).unwrap_or_else(|e| {
                eprintln!("emit error for {path}: {e}");
                std::process::exit(2);
            });
            let bytes = em.finish();
            stats.bytes = bytes.len();
            let out = format!(
                "{}/{}.ours.abc",
                outdir,
                std::path::Path::new(path)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
            );
            std::fs::write(&out, &bytes).unwrap_or_else(|e| {
                eprintln!("cannot write {out}: {e}");
                std::process::exit(2);
            });
            println!(
                "{path}: methods={} classes={} scripts={} bodies={} pool_entries={} bytes={}",
                stats.methods,
                stats.classes,
                stats.scripts,
                stats.bodies,
                stats.pool_entries,
                bytes.len()
            );
        }
        return;
    }
    if args.len() != 3 && args.len() != 4 {
        eprintln!("usage: abc_emit_file <src.as|src.mxml> [out.abc]");
        std::process::exit(2);
    }
    let src = read_source(&args[1]);
    let prog = parse_source(&args[1], &src);
    let mut em = ash_abc_emit::emitter::Emitter::new();
    // Probe oracles are `-optimize=false` SDK output, which keeps
    // `MethodInfo` debug names and parameter names.
    em.set_debug(true);
    let mut stats = em.emit_program(&prog).unwrap_or_else(|e| {
        eprintln!("emit error: {e}");
        std::process::exit(2);
    });
    let bytes = em.finish();
    stats.bytes = bytes.len();
    if args.len() == 3 {
        std::fs::write(&args[2], &bytes).unwrap_or_else(|e| {
            eprintln!("cannot write {}: {e}", args[2]);
            std::process::exit(2);
        });
    }
    println!(
        "methods={} classes={} scripts={} bodies={} pool_entries={} bytes={}",
        stats.methods,
        stats.classes,
        stats.scripts,
        stats.bodies,
        stats.pool_entries,
        bytes.len()
    );
}

fn read_source(path: &str) -> String {
    let mut src = std::fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        std::process::exit(2);
    });
    if std::path::Path::new(path)
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("mxml"))
    {
        src = extract_mxml_script(&src).unwrap_or_else(|| {
            eprintln!("no <Script> body in {path}");
            std::process::exit(2);
        });
    }
    src.strip_prefix('\u{feff}').unwrap_or(&src).to_string()
}

fn parse_source(path: &str, src: &str) -> ash_asc_parser::ast::Program {
    ash_asc_parser::parser::parse(src).unwrap_or_else(|e| {
        eprintln!("parse error in {path}: {e}");
        std::process::exit(2);
    })
}

/// First `<Script>` block of an MXML file, CDATA wrappers stripped.
fn extract_mxml_script(src: &str) -> Option<String> {
    for open in ["<fx:Script>", "<mx:Script>", "<s:Script>", "<Script>"] {
        if let Some(start) = src.find(open) {
            let body_start = start + open.len();
            let close = open.replace('<', "</");
            let end = src[body_start..].find(&close)?;
            let mut body = src[body_start..body_start + end].to_string();
            if let Some(s) = body.strip_prefix("<![CDATA[") {
                body = s.to_string();
            }
            if let Some(s) = body.strip_suffix("]]>") {
                body = s.to_string();
            }
            return Some(body);
        }
    }
    None
}
