//! Output phase for one successful compile: parse-tree/doc early
//! returns, ABC emission, optimizer handling, and the
//! `.abc`/`.il`/`.exe`/`.swf` writes with stderr summaries.

use std::fmt::Write as _;
use std::path::Path;

use ash_asc_parser::ast::Program;

use crate::compile::{Flow, flush_sink, summary};
use crate::options::Options;
use crate::outputs;
use crate::report::{DiagRow, render};
use crate::swf::{SwfError, encode_swf, parse_swf_options};

/// `-o2` optimizer-config handling (`GlobalOptimizer.optimize`
/// validation fall-through + plugin/unknown error blocks).
/// `Some(Stop)` means the AssertionError crash path fired.
#[expect(
    clippy::too_many_lines,
    reason = "trace-text blocks for each optimizer failure shape"
)]
fn apply_o2_configs(
    configs: &[(String, String)],
    sink: &mut String,
    log_writer: &mut Option<std::io::BufWriter<std::fs::File>>,
    err: &mut dyn std::fmt::Write,
) -> Option<Flow> {
    if configs.is_empty() {
        flush_sink(sink, log_writer, err);
        let _ = writeln!(err, "Exception in thread \"main\" java.lang.AssertionError");
        let _ = writeln!(
            err,
            "\tat adobe.abc.GlobalOptimizer$InputAbc.readScript(GlobalOptimizer.java:966)"
        );
        let _ = writeln!(
            err,
            "\tat adobe.abc.GlobalOptimizer$InputAbc.readAbc(GlobalOptimizer.java:528)"
        );
        let _ = writeln!(
            err,
            "\tat adobe.abc.GlobalOptimizer.optimize(GlobalOptimizer.java:3695)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:442)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:609)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Main.handleFile(Main.java:557)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Main.main(Main.java:364)"
        );
        return Some(Flow::Stop(1));
    }
    let mut o2_crash = false;
    let mut o2_broke = false;
    for (name, value) in configs {
        if name.eq_ignore_ascii_case("-plugin") {
            let _ = writeln!(
                sink,
                "Unable to initialize plugin {value} due to: java.lang.ClassNotFoundException: {value}"
            );
            o2_crash = true;
            continue;
        }
        if !outputs::o2_passes_validation(name) {
            let _ = writeln!(sink, "Unable to optimize due to:");
            let _ = writeln!(
                sink,
                "java.lang.IllegalArgumentException: Unknown -o2:configuration_value {name}"
            );
            let _ = writeln!(
                sink,
                "\tat adobe.abc.GlobalOptimizer.optimize(GlobalOptimizer.java:3681)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:442)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:609)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Main.handleFile(Main.java:557)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Main.main(Main.java:364)"
            );
            o2_broke = true;
            break;
        }
        if let Some(plugin) = outputs::o2_plugin_name(name) {
            let _ = writeln!(sink, "Unable to optimize due to:");
            let _ = writeln!(
                sink,
                "java.lang.IllegalArgumentException: No plugin named {plugin} is loaded."
            );
            let _ = writeln!(
                sink,
                "\tat adobe.abc.GlobalOptimizer.optimize(GlobalOptimizer.java:3674)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:442)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:609)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Main.handleFile(Main.java:557)"
            );
            let _ = writeln!(
                sink,
                "\tat macromedia.asc.embedding.Main.main(Main.java:364)"
            );
            o2_broke = true;
            break;
        }
        o2_crash = true;
    }
    if o2_crash && !o2_broke {
        flush_sink(sink, log_writer, err);
        let _ = writeln!(err, "Exception in thread \"main\" java.lang.AssertionError");
        let _ = writeln!(
            err,
            "\tat adobe.abc.GlobalOptimizer$InputAbc.readScript(GlobalOptimizer.java:966)"
        );
        let _ = writeln!(
            err,
            "\tat adobe.abc.GlobalOptimizer$InputAbc.readAbc(GlobalOptimizer.java:528)"
        );
        let _ = writeln!(
            err,
            "\tat adobe.abc.GlobalOptimizer.optimize(GlobalOptimizer.java:3695)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:442)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:609)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Main.handleFile(Main.java:557)"
        );
        let _ = writeln!(
            err,
            "\tat macromedia.asc.embedding.Main.main(Main.java:364)"
        );
        return Some(Flow::Stop(1));
    }

    None
}

/// `-swf` output tail (invalid options line, number-format crash,
/// or the written `.swf` summary).
fn emit_swf_outcome(
    scriptname: &str,
    out_dir: &Path,
    flags: &Options,
    bytes: &[u8],
    sink: &mut String,
    log_writer: &mut Option<std::io::BufWriter<std::fs::File>>,
    err: &mut dyn std::fmt::Write,
) -> Flow {
    if !flags.swf_options.is_empty() {
        match parse_swf_options(&flags.swf_options) {
            Err(SwfError::InvalidOptions) => {
                let _ = writeln!(
                    sink,
                    "ERROR: invalid -swf options, should be classname,width,height"
                );
            }
            Err(SwfError::NumberFormat { input, line }) => {
                flush_sink(sink, log_writer, err);
                let _ = writeln!(
                    err,
                    "Exception in thread \"main\" java.lang.NumberFormatException: For input string: \"{input}\""
                );
                let _ = writeln!(
                    err,
                    "\tat java.base/java.lang.NumberFormatException.forInputString(NumberFormatException.java:67)"
                );
                let _ = writeln!(
                    err,
                    "\tat java.base/java.lang.Integer.parseInt(Integer.java:529)"
                );
                let _ = writeln!(
                    err,
                    "\tat java.base/java.lang.Integer.parseInt(Integer.java:626)"
                );
                let _ = writeln!(
                    err,
                    "\tat macromedia.asc.embedding.SwfMaker.EncodeABC(SwfMaker.java:{line})"
                );
                let _ = writeln!(
                    err,
                    "\tat macromedia.asc.embedding.Compiler.makeSwf(Compiler.java:516)"
                );
                let _ = writeln!(
                    err,
                    "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:493)"
                );
                let _ = writeln!(
                    err,
                    "\tat macromedia.asc.embedding.Compiler.doCompile(Compiler.java:609)"
                );
                let _ = writeln!(
                    err,
                    "\tat macromedia.asc.embedding.Main.handleFile(Main.java:557)"
                );
                let _ = writeln!(
                    err,
                    "\tat macromedia.asc.embedding.Main.main(Main.java:364)"
                );
                return Flow::Stop(1);
            }
            Ok(params) => {
                let data = encode_swf(bytes, &params, flags.target == 2);
                let _ = std::fs::write(out_dir.join(format!("{scriptname}.swf")), &data);
                let _ = writeln!(sink, "{scriptname}.swf, {} bytes written", data.len());
            }
        }
    }
    flush_sink(sink, log_writer, err);
    Flow::Continue
}

/// Emit outputs for a merged program that resolved cleanly.
/// `sink` accumulates summary lines (flushed to the log file when
/// `-log` redirected stderr); diagnostics go to `err`.
#[expect(
    clippy::too_many_arguments,
    reason = "one filespec's output context travels together"
)]
pub fn emit_outputs(
    scriptname: &str,
    file_name: &str,
    out_dir: &Path,
    flags: &Options,
    merged: &Program,
    doc_units: &[crate::doc::DocUnit],
    sink: &mut String,
    log_writer: &mut Option<std::io::BufWriter<std::fs::File>>,
    err: &mut dyn std::fmt::Write,
) -> Flow {
    if flags.show_parsetrees {
        let _ = std::fs::write(
            out_dir.join(format!("{scriptname}.p")),
            outputs::parse_tree_dump(merged),
        );
        flush_sink(sink, log_writer, err);
        return Flow::Continue;
    }
    if flags.emit_doc_info {
        let _ = std::fs::write(
            out_dir.join(format!("{scriptname}.xml")),
            crate::doc::doc_xml(doc_units, file_name),
        );
        let _ = writeln!(
            sink,
            "wrote .xml doc file: {}/{scriptname}.xml",
            out_dir.display()
        );
        flush_sink(sink, log_writer, err);
        return Flow::Continue;
    }

    // Number nodes at the emit boundary: the merged
    // program splices included files' statements (per-file ids
    // collide), and ident facts key by NodeId. Numbering is
    // idempotent on single-file programs.
    let mut numbered = merged.clone();
    ash_asc_parser::visit::number_nodes(&mut numbered);
    let facts = {
        let mut resolver = ash_asc_semantics::semantics::Resolver::new();
        resolver.add_source("", &numbered);
        resolver.lowering(None, None)
    };

    // Emit through the abc emitter directly (asc-alone: no
    // playerglobal chains, trace kept, file-private rank 0).
    let mut emitter = ash_abc_emit::Emitter::new();
    emitter.set_import_facts(facts.imports);
    emitter.set_class_facts(facts.classes);
    emitter.set_namespace_facts(facts.namespaces);
    emitter.set_ident_facts(facts.ident_uses);
    emitter.set_strict(flags.use_static_semantics);
    emitter.set_debug(flags.emit_debug_info);
    emitter.set_debug_ops(flags.emit_debug_info);
    emitter.set_omit_trace(false);
    emitter.set_file_private_rank(Some(0));
    emitter.set_source_name(Some(file_name.to_string()));
    let mut bytes = match emitter.emit_program_with(&numbered, None) {
        Ok(_) => emitter.finish(),
        Err(error) => {
            let row = DiagRow::unpositioned(None, error.to_string());
            render(&row, flags.sanity_mode, err);
            summary(sink, 1);
            flush_sink(sink, log_writer, err);
            return Flow::Continue;
        }
    };
    if flags.optimize {
        bytes = outputs::optimize_abc(&bytes);
    }
    if let Some(configs) = &flags.optimizer_configs
        && let Some(flow) = apply_o2_configs(configs, sink, log_writer, err)
    {
        return flow;
    }

    if flags.show_instructions || flags.show_machinecode {
        let _ = std::fs::write(
            out_dir.join(format!("{scriptname}.il")),
            outputs::il_dump(&bytes, flags.show_machinecode),
        );
    }
    let abc_path = out_dir.join(format!("{scriptname}.abc"));
    if let Err(error) = std::fs::write(&abc_path, &bytes) {
        let _ = writeln!(
            sink,
            "java.io.IOException: {} ({error})",
            abc_path.display()
        );
    }
    let _ = writeln!(sink);
    if flags.swf_options.is_empty() && !flags.sanity_mode {
        let _ = writeln!(sink, "{scriptname}.abc, {} bytes written", bytes.len());
    }

    if let Some(exe_path) = &flags.avmplus_exe {
        match std::fs::read(exe_path) {
            Ok(exe_bytes) => {
                let data = outputs::projector_bytes(&exe_bytes, &bytes);
                let _ = std::fs::write(out_dir.join(format!("{scriptname}.exe")), &data);
                let _ = writeln!(sink, "{scriptname}.exe, {} bytes written", data.len());
            }
            Err(error) => {
                let _ = writeln!(sink, "java.io.FileNotFoundException: {exe_path} ({error})");
                let _ = writeln!(sink, "{scriptname}.exe, 0 bytes written");
            }
        }
    }

    if !flags.swf_options.is_empty() {
        return emit_swf_outcome(scriptname, out_dir, flags, &bytes, sink, log_writer, err);
    }

    flush_sink(sink, log_writer, err);
    Flow::Continue
}
