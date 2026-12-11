export const meta = {
  name: 'coverage-parity-compare',
  description: 'Half 2 of coverage-guided parity: run the port against the fabricated corpus, cluster divergences, fix the top clusters, final gate and coverage report. Run after coverage-parity-fabricate and after code-editing runs finish',
  phases: ['Harness', 'Fix', 'Report'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const FLEX_HOME = '/home/user/Applications/apache-flex-sdk-4.16.1-bin';
const OUT = ROOT + '/docs/workflow';
const FAB = ROOT + '/tests/fabricated';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const BASE = `Project rules: reference compiler is the binary SDK at ${FLEX_HOME} (never ant-build); Java sources at ${SRC}. Hand-rolled emitters, no template engine, quick-xml 0.42 only, Ruffle swf crate for SWF. No visual testing. Never weaken or delete tests or golden assertions. Never use pkill -f; kill your own processes by exact PID. Never guess or invent URLs: if you must download something (JaCoCo), find the official project page through a web search, cite the source link in your doc, and download into /tmp/opencode (or ~/tmp/coverage). Scratch under /tmp/opencode. Do not git-commit. Reply with a short factual summary (max 15 lines) with measured numbers.`;

const LINT = `Everything you add to the repo must satisfy the repo lint and layout policy (docs/workflow/clippy-fix-plan.md): cargo fmt clean, cargo clippy --workspace --all-targets -- -D warnings clean, no #[cfg(test)] under src/ (unit tests in tests/unit/), no non-generated .rs file over 400 lines, every #[allow] has a reason. Python helper scripts are stdlib-only, PEP 723 style with uv run --script where they need anything else, and each stays under 400 lines.`;


const have = await agent(
  `Precheck only, change nothing. Verify that the fabrication half has run: ${OUT}/coverage-baseline.md, ${OUT}/coverage-scope.md, ${OUT}/fabricated-as3.md (and the other fabricated-<area>.md files), an index per area (${FAB}/<area>/cases.tsv, or ${FAB}/<area>/cases/cases.tsv for cli-config and mxml) and tests/coverage/measure.sh exist and are non-empty, and that python3 -I scripts/check-layout.py, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings and cargo test --workspace --no-fail-fast are green on the current tree (no code-editing workflow may be active: if the build is broken by someone else's mid-edit, wait a few minutes and retry up to 3 times). Reply READY plus the case count per area, or NOT READY plus exactly what is missing or red. ${BASE}`,
  { phase: 'Harness', label: 'precheck', model: MODEL },
);
if (!String(have).includes('READY') || String(have).includes('NOT READY')) {
  return { stopped: 'precheck failed', have };
}
// ------------------------------------------------------------------ Harness
const harness = await agent(
  `Build the parity harness for the fabricated corpus and run the port against it. Read every ${OUT}/fabricated-*.md and the layout of ${FAB}. In the golden-harness crate (follow its existing structure and the repo layout rules: tests under tests/, files under 400 lines, no cfg(test) in src) add a test target 'fabricated' that, for every case in every area index (${FAB}/<area>/cases.tsv; cli-config and mxml keep theirs at ${FAB}/<area>/cases/cases.tsv; columns differ slightly per area, read each docs/workflow/fabricated-<area>.md and the rebless.sh of the area, and notes there about reference nondeterminism: masked hash suffixes like <HASH>, names-only tag checks for volatile cases, majority-vote reblessing, random __embed_mxml_<digits> suffixes) runs our mxmlc-cli with the same command line, computes the same compact fingerprint (exit code, normalized stdout/stderr with paths masked, SWF tag-name sequence with per-tag payload sizes, normalized link-report digest) and compares it to the expected fingerprint. Failures must not fail cargo test by default: produce a machine-readable report (JSON lines per case: id, area, status match/diverge/crash/timeout, first divergence kind and text) written to /tmp/opencode/fabricated-report.jsonl, plus an env switch FABRICATED_STRICT=1 that makes divergences fail (for CI later) and an explicit allow-list file ${FAB}/known-divergences.tsv (id, reason) that is subtracted before strict mode fails. Also a runner script tests/fabricated/run.sh that builds in release mode and runs the corpus in parallel with a per-case timeout. Then run it and write ${OUT}/fabricated-parity.md: per area pass rate, divergence kinds (exit code, diagnostics text, diagnostics presence, tag stream, size, link-report, crash, timeout), and clusters: group divergences by normalized first-difference text and by the Rust file/function likely responsible, ranked by case count (top 30 clusters with 2 example case ids each). ${LINT} ${BASE}`,
  { phase: 'Harness', label: 'parity-harness', model: MODEL },
);
log('Harness done.');

// ------------------------------------------------------------------ Fix
const FIX_RULES = `Read ${OUT}/fabricated-parity.md first (clusters), then the Java source of the code the reference runs for your clusters (the coverage data tells you which classes) and fix the port in the crates named in your scope so the divergences close: match the reference exactly (messages, order, exit codes, tag streams), never special-case a case id, never edit expected fingerprints or the corpus to make a case pass (if the reference itself is nondeterministic or environment-dependent, put the case in ${FAB}/known-divergences.tsv with the evidence). Work through the top clusters of your scope by case count, up to the first 8 clusters or what you can finish, verify each by re-running the fabricated harness for the affected cases (cargo test -p golden-harness --test fabricated with a filter, or tests/fabricated/run.sh) and by cargo test --workspace plus cargo clippy --workspace --all-targets -- -D warnings (keep the repo lint policy). Do not weaken any existing golden or unit test; add regression tests in the crate's tests/unit or tests dir for each fixed behavior class. Report before/after pass counts for your scope, the clusters fixed, and the clusters left with a one-line cause each (append them to ${OUT}/fabricated-parity.md under a section named after your scope). Siblings edit other crates concurrently: re-read a file before editing it, keep Cargo.toml edits merge-only, and if a sibling's mid-edit breaks the build outside your files, wait and retry, then report it. ${LINT} ${BASE}`;

const fix = await parallel([
  () => agent(`Fix agent 1 of 5. Scope: clusters in areas 'as3' and 'mutation' that originate in crates/asc-frontend (lexer, parser, semantics, diagnostics text and positions). ${FIX_RULES}`,
    { phase: 'Fix', label: 'fix-asc', model: MODEL }),
  () => agent(`Fix agent 2 of 5. Scope: clusters in area 'mxml' that originate in crates/flex-mxml and crates/flex-as3 (MXML parser, gen, binding, state, skin, metadata, diagnostics). ${FIX_RULES}`,
    { phase: 'Fix', label: 'fix-mxml-as3', model: MODEL }),
  () => agent(`Fix agent 3 of 5. Scope: clusters in area 'css-media' (crates/flex-css, crates/flex-media, embed handling in flex-compiler-core adapters). ${FIX_RULES}`,
    { phase: 'Fix', label: 'fix-css-media', model: MODEL }),
  () => agent(`Fix agent 4 of 5. Scope: clusters in area 'cli-config' (crates/flex-config, crates/mxmlc-cli option parsing, help and error text, config layering, flex-localization if messages are missing). ${FIX_RULES}`,
    { phase: 'Fix', label: 'fix-cli-config', model: MODEL }),
  () => agent(`Fix agent 5 of 5. Scope: clusters in area 'link-swc' and anything that originates in crates/flex-linker, crates/flex-swc, crates/abc or flex-compiler-core resolve/prelink (library path semantics, RSL, link reports, SWF tag streams, ABC emission differences found by the corpus). ${FIX_RULES}`,
    { phase: 'Fix', label: 'fix-link-swc-abc', model: MODEL }),
]);
log('Fix done.');

// ------------------------------------------------------------------ Report
const report = await agent(
  `Final measurement and report. (1) Re-run the full gate: python3 -I scripts/check-layout.py, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace --no-fail-fast; fix cross-agent seams until clean. (2) Re-run the fabricated parity corpus and the blessed corpus; update ${OUT}/fabricated-parity.md with before/after per area and the ranked remaining clusters. (3) Measure the Rust side too: cargo llvm-cov (install through cargo if missing, no system changes) over cargo test --workspace and over the fabricated run, summarise per-crate line coverage in ${OUT}/coverage-rust.md, and list the biggest uncovered functions per crate that correspond to Java code the fabricated corpus DID cover (that is a missing-port signal) versus code the reference never ran either. (4) Write ${OUT}/coverage-parity-summary.md: reference coverage before and after fabrication per in-scope package, kept inputs per area, pass rate of the port per area, the allow-listed known divergences with reasons, what is out of scope (from coverage-scope.md), and an honest statement of what the evidence does and does not show (coverage is not equivalence). (5) Add a CI-ready command list to tests/fabricated/README. (6) Because the earlier finish-phase6 run stopped before its measure step: re-run the 50-case blessed golden measurement, rewrite ${OUT}/e2e-status.md (per-case table: exit, stdout, stderr, compiles, loads, tag-stream, link-report, ABC bytes; before/after vs exit/stdout/stderr 50/50, compiles 28, loads 28/28, tag-stream 21/28, link-report exact 0/28) and update the per-phase status lines in ${ROOT}/docs/plan-mxmlc-rs.md (done / partial / not started) based on evidence. ${LINT} ${BASE}`,
  { phase: 'Report', label: 'report', model: MODEL },
);



return { have, harness, fix, report };
