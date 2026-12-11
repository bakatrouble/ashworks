export const meta = {
  name: 'implement-parity',
  description: 'Close the e2e blockers: real ABC in the driver, framework linkage, movie structure, diagnostics, link-report, multi-file staging; re-measure golden parity',
  phases: ['Core', 'Reports', 'Measure'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const OUT = ROOT + '/docs/workflow';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const RULES = `Ground rules: start by reading ${OUT}/e2e-status.md (50-case table + ranked blocker list), ${ROOT}/docs/plan-mxmlc-rs.md and the spike docs relevant to your task; the codebase is the source of truth, extend it, do not restart. Work only in the files named in your task; siblings edit other crates concurrently, so re-read a file before editing it, make Cargo.toml edits merge-only, and add new modules instead of rewriting shared ones. Hand-rolled emitters, no template engine, no new XML crates (quick-xml 0.42), Ruffle swf crate for SWF. Reference is the binary SDK at /home/user/Applications/apache-flex-sdk-4.16.1-bin (FLEX_HOME; never ant-build); Java sources at ${SRC}. Never weaken golden assertions; mark unsupported cases explicitly. Verify by execution: cargo test for every crate you touch passes with clippy clean, and the workspace still builds. Scratch files under /tmp/opencode. Do not git-commit. Append status, coverage and remaining gaps to the doc named in your task and reply with a short factual summary (max 15 lines), including measured numbers.`;

const [abcWire, fwLink, movie, diag] = await parallel([
  () =>
    agent(
      `Blocker 1: wire the real ABC emitter into the driver. In crates/flex-compiler-core (adapters.rs and friends) make the asc adapter generate() lower asc-frontend AST plus the flex-as3 pass output through crates/abc emitter into real ABC bytes carried on the CompilationUnit; the mxml adapter must feed its generated AS3 through the same path; the css adapter likewise. Replace the UTF-8-text-as-payload shortcut and the linker's minimal_abc_bytes fallback (linker side: only the accessor for unit ABC, leave crates/flex-linker/src/link.rs layout to the framework-link sibling). Handle ABC pool/trait fidelity gaps you hit in crates/abc. Validate: ABC from the 42 AS3 samples and blessed mxml/as cases re-parses in the Ruffle AVM2 reader; report structural diff counts (methods/classes/traits) vs ABC extracted from binary-SDK outputs for at least 5 blessed compiling cases. Update ${OUT}/spike-core-driver.md. ${RULES}`,
      { phase: 'Core', label: 'abc-wire', model: MODEL },
    ),
  () =>
    agent(
      `Blockers 2, 8, 9: framework linkage. In crates/flex-linker (link.rs and a new module) and crates/flex-swc plus the SWC seeding in crates/mxmlc-cli: link real library.swf ABCs from the SWC libpath instead of the placeholder, via the SwcContext/LibrarySwfIndex DoABC to script join (definition to ABC bytes) computing the dependency closure of what the compiled units reference (inherits/namespace/expression/signature deps, only the definitions actually reachable, ordered like Java's SimpleMovie/FlexMovie), honouring external vs library linkage. Expose the first-wins SwcGroup iteration handle so the CLI does not re-walk CachedSwc.catalog. Fold the _framework_version stamp into the movie metadata path as the reference does. Validate: for the 28 compiling blessed cases, linked SWF size within 10 percent of the blessed one, and the set of DoABC script names compared to the blessed SWF listed in your doc. Update ${OUT}/media-wiring.md and ${OUT}/spike-swc.md. ${RULES}`,
      { phase: 'Core', label: 'framework-link', model: MODEL },
    ),
  () =>
    agent(
      `Blocker 3 and 10: movie structure. In a new module crates/flex-linker/src/movie.rs (call it from link.rs with a minimal, merge-safe edit): emit FlexMovie-faithful tag layout: FileAttributes, Metadata (RDF with volatile compile-date handled so it is maskable), ProductInfo with real build stamps, ScriptLimits, FrameLabel, ExportAssets, multi-frame structure with the Flex preloader/bootstrap frame arrangement (frame 1 loader + frame 2 application, SymbolClass per frame, factory class wiring), asset Define* tags via flex-media for embeds. Study the blessed SWFs in tests/blessed/cases (tag order, per-frame content) and mirror them; reuse flex-swf to dump tag streams. Validate: tag-name sequence (ignoring DoABC2 payload bytes) of our output equals the blessed one for as many compiling blessed cases as possible; report the count and the first divergence per failing case. Update ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Core', label: 'movie-structure', model: MODEL },
    ),
  () =>
    agent(
      `Blockers 5 and 6: diagnostics parity. (a) Method-level resolution: in crates/asc-frontend (semantics.rs) and crates/flex-as3 implement the usage analysis producing 'Call to a possibly undefined method X through a reference with static type Y', the 'file(line): col:' spans plus source excerpt carets exactly as the blessed stderr for listcollectionview-sort (11 errors) shows; compare with the blessed stderr in tests/blessed/cases. (b) In crates/flex-mxml gen: the 'Unable to locate specified base class X for component class Y' message shape for gfx-tags-testscript. Do not touch flex-compiler-core or flex-linker. Validate by diffing our stderr to the blessed stderr for both cases and for every other blessed rejection (22 cases), report exact-match counts before and after. Update ${OUT}/spike-asc.md and ${OUT}/spike-mxml-gen.md. ${RULES}`,
      { phase: 'Core', label: 'diagnostics', model: MODEL },
    ),
]);
log('Core phase done.');

const [linkReport, staging] = await parallel([
  () =>
    agent(
      `Blocker 4: link-report parity. In crates/flex-linker (new link_report.rs) and the mxmlc-cli option plumbing: generate the -link-report XML with Java's section structure (pre, ext, scripts with defs/pre/dep and dep type attributes, optimizedsize, digests where the reference emits them, canonical ordering), using the real linked unit and SWC data now available from the earlier phase. Compare to the blessed link-report for every compiling case in tests/blessed/cases using a normalizing XML diff (quick-xml); report exact and structural match counts and the first divergence per failing case. Update ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Reports', label: 'link-report', model: MODEL },
    ),
  () =>
    agent(
      `Blocker 7: multi-file staging. In crates/flex-compiler-core resolve.rs and the mxmlc-cli plumbing: -source-path sibling pulling beyond the target's parent dir (package-structured lookups for imports/base classes/MXML custom namespaces/manifest mappings), locale resource-bundle handling (-locale, -source-path with {locale} expansion), themes and RSL options so the remaining non-compiling blessed cases (ListCollectionView_Sort flexunit lib etc.) get as far as the reference does. Validate by re-running cargo test -p golden-harness and cargo test -p mxmlc-cli and report the exit/stdout/stderr match counts over all 50 cases before and after. Update ${OUT}/spike-core-driver.md. ${RULES}`,
      { phase: 'Reports', label: 'staging', model: MODEL },
    ),
]);
log('Reports phase done.');

const measure = await agent(
  `Measure and reconcile. Read the doc updates from the previous agents in ${OUT}, fix cross-crate seams left between them (compile errors, API mismatches, duplicated logic), make cargo test --workspace and cargo clippy --workspace --all-targets clean (fix real warnings; do not allow(...) them away). Then re-run the 50-case golden measurement as in ${OUT}/e2e-status.md and rewrite that file: per-case table (compiles / loads in Ruffle reader / tag-stream equals blessed / link-report equals blessed / diagnostics equals blessed), before/after totals against the previous numbers (exit 49/50, stdout 50/50, stderr 48/50, tag-stream 0/28, link-report 0/28), and a freshly ranked blocker list for the next iteration. Do not weaken assertions. ${RULES}`,
  { phase: 'Measure', label: 'measure', model: MODEL },
);

return { abcWire, fwLink, movie, diag, linkReport, staging, measure };
