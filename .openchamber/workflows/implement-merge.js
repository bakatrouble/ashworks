export const meta = {
  name: 'implement-merge',
  description: 'Fix spark-form, merge ABCs per frame, per-use dependency resolution, link-report pre/dep, multi-frame generated units, MXML codegen fidelity; re-measure golden parity',
  phases: ['Core', 'Wiring', 'Measure'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const OUT = ROOT + '/docs/workflow';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const RULES = `Ground rules: start by reading ${OUT}/e2e-status.md (50-case table + ranked blocker list), ${ROOT}/docs/plan-mxmlc-rs.md and the spike docs relevant to your task; the codebase is the source of truth, extend it, do not restart. Work only in the files named in your task; siblings edit other crates concurrently, so re-read a file before editing it, make Cargo.toml edits merge-only, and add new modules instead of rewriting shared ones. Hand-rolled emitters, no template engine, no new XML crates (quick-xml 0.42), Ruffle swf crate for SWF. Reference is the binary SDK at /home/user/Applications/apache-flex-sdk-4.16.1-bin (FLEX_HOME; never ant-build); Java sources at ${SRC}. Never weaken golden assertions; mark unsupported cases explicitly. Verify by execution: cargo test for every crate you touch passes with clippy clean, and the workspace still builds. Scratch files under /tmp/opencode. Do not git-commit. Append status, coverage and remaining gaps to the doc named in your task and reply with a short factual summary (max 15 lines), including measured numbers.`;

const [mxmlFix, abcMerge, perUse, linkRep] = await parallel([
  () =>
    agent(
      `Fix the one regression and tighten MXML codegen in crates/flex-mxml (gen.rs). (1) spark-form: looks_like_code at gen.rs around line 2458 misclassifies text="(ex. 123 Main Street)" as an event-handler body; gate the code heuristic on event attributes (EVENT_ATTRS membership) so non-event attributes go to property assignment; port Java's actual rule (see ImplementationCompiler / TextParser / AttributeHandler in ${SRC}/modules/compiler/src/java/flex2/compiler/mxml) rather than a heuristic wherever the Java rule is knowable; add a regression test and a snapshot. (2) For every blessed MXML case in tests/corpus.tsv, obtain the reference generated AS3 with the binary SDK (mxmlc -keep-generated-actionscript, into /tmp/opencode, never into the repo) and diff against our gen output; fix the top deviations that are cheap (ordering, naming, missing members), record the rest as a ranked list. Report per-case line-diff counts before and after. Update ${OUT}/spike-mxml-gen.md. ${RULES}`,
      { phase: 'Core', label: 'mxml-fix-fidelity', model: MODEL },
    ),
  () =>
    agent(
      `Tag-stream parity: ABC merging. Reference output has one merged DoABC2 per frame where we emit one DoABC2 per linked script (up to ~880). In crates/abc add merge.rs: merge many ABC files into one (constant pools deduped and re-indexed the way the reference does it, method/class/script/metadata index remapping, script ordering preserved) with exhaustive round-trip tests through the Ruffle AVM2 reader on real framework ABCs from the SWC library.swf files. In crates/flex-linker add the PostLink hook that merges per-frame ABCs and emits a single DoABC2 per frame; study Java PostLink / SimpleMovie / the ABC concatenation path (and whether the reference actually merges or keeps scripts separate: check the blessed SWFs' DoABC2 counts and sizes first, and implement what the reference really does). Validate: DoABC2 count per frame equals the blessed SWF for as many of the 27 compiling cases as possible; report the count of cases where the tag stream (names plus per-tag payload sizes) now matches. Update ${OUT}/spike-abc.md and ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Core', label: 'abc-merge', model: MODEL },
    ),
  () =>
    agent(
      `Per-use dependency resolution. Wildcard imports currently over-link whole packages (4-11x scripts) and ASC analysis is isolated per unit. In crates/asc-frontend (semantics.rs) and crates/flex-as3 (dependency kinds i/n/s/e as ASC's SymbolTable records them: inheritance, namespace, signature, expression) compute, per unit, exactly the definitions actually referenced (names resolved against imports, package, global scope and SWC catalog via a trait boundary), and expose them as the unit's dependency list. Replace the wildcard over-approximation in the adapter path in crates/flex-compiler-core resolve.rs / adapters.rs (minimal, merge-safe edits; flex-compiler-core is also touched by one sibling for generated units, re-read before editing). Validate: number of linked scripts per blessed compiling case versus the blessed link-report script count (e.g. hello-world 741 vs ours, wildcard cases previously 871), report before/after for all 27. Update ${OUT}/spike-asc.md and ${OUT}/e2e-status.md section on linkage only if you add a new subsection. ${RULES}`,
      { phase: 'Core', label: 'per-use-deps', model: MODEL },
    ),
  () =>
    agent(
      `Link-report pre/dep parity. In crates/flex-linker link_report.rs and the mxmlc-cli plumbing: fix pre/dep sections (def/pre/dep ordering, dep type attributes if the reference emits them, external-defs ext/missing content, en_US resourceBundle edges, canonical ordering), sizes in real ABC bytes of the unit, and the 2 unexplained pruning scripts noted in ${OUT}/spike-linker.md section 6. optimizedsize stays equal to size (no optimizer yet): record that as an expected known deviation and make the harness tolerate exactly that attribute through an explicit, documented allow-list entry, not a blanket skip. Use tests/blessed link-report files for the 28 cases via the existing parity harness mxmlc-cli/tests/link_report_parity.rs. Do not edit abc, asc-frontend or flex-mxml. Report exact and structural match counts before and after plus the first divergence for each failing case. Update ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Core', label: 'link-report-prepdep', model: MODEL },
    ),
]);
log('Core phase done.');

const [multiFrame, genUnits] = await parallel([
  () =>
    agent(
      `Multi-frame path in crates/mxmlc-cli (main.rs / pipeline code): switch the CLI from the single-frame link to link_flex_movie so a Flex application with preloader produces the reference two-frame layout (frame 1 preloader/bootstrap, frame 2 application with SymbolClass wiring and factory class), honouring -use-network, -static-link-runtime-shared-libraries, -frames.frame options, background color, size, page title, default script limits. Verify with the movie tag-sequence test in flex-linker (28/28 must stay green) and the 50-case matrix; report tag-stream match counts. Update ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Wiring', label: 'multi-frame-cli', model: MODEL },
    ),
  () =>
    agent(
      `Generated units via PreLink in crates/flex-compiler-core (prelink.rs, adapters) and the generated-class emitters they need: port what flex2.tools.PreLink / FlexInit / SystemManager / the bootstrap generator produce (_Application_mx_managers_SystemManager, FlexInit, _Style / StyleModule units, mixin lists, resource-module bits, -frames and -keep-generated handling) as real units fed through the same asc then abc path, so the link includes the generated units the blessed link-reports list. Compare the list of generated script names with the blessed link-reports for the 27 compiling cases and report matches. Update ${OUT}/spike-core-driver.md. ${RULES}`,
      { phase: 'Wiring', label: 'generated-units', model: MODEL },
    ),
]);
log('Wiring phase done.');

const measure = await agent(
  `Measure and reconcile. Read the doc updates from the previous agents in ${OUT}, fix cross-crate seams between them (compile errors, API mismatches, duplicated logic), and make cargo test --workspace and cargo clippy --workspace --all-targets clean (fix real warnings; no allow(...) shortcuts). Then re-run the 50-case golden measurement as in ${OUT}/e2e-status.md (exit, stdout, stderr, compiles, loads in Ruffle reader, tag-stream equals blessed, link-report equals blessed, size ratio vs blessed) and rewrite that file with the per-case table, before/after totals against the previous numbers (exit 49/50, stdout 49/50, stderr 49/50, loads 27/27, tag-stream 0/27, link-report 0/28), and a freshly ranked blocker list. Do not weaken assertions. ${RULES}`,
  { phase: 'Measure', label: 'measure', model: MODEL },
);

return { mxmlFix, abcMerge, perUse, linkRep, multiFrame, genUnits, measure };
