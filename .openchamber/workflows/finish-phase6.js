export const meta = {
  name: 'finish-phase6',
  description: 'Lint/format/layout hygiene first (plan: docs/workflow/clippy-fix-plan.md; tests under tests/unit, 400-line cap, clippy -D warnings), then finish MXML completion, compat-flags integration, integration pool and final measure',
  phases: ['Regressions', 'Autofix', 'LayoutWave1', 'LayoutWave2', 'Gate', 'Features', 'Pool', 'Measure'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const OUT = ROOT + '/docs/workflow';
const PLAN = OUT + '/clippy-fix-plan.md';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const BASE = `Project rules: hand-rolled emitters, no template engine, quick-xml 0.42 only, Ruffle swf crate for SWF, no new XML crates. Reference is the binary SDK at /home/user/Applications/apache-flex-sdk-4.16.1-bin (FLEX_HOME; never ant-build); Java sources at ${SRC}. No visual testing. Never weaken or delete tests or golden assertions; mark unsupported cases explicitly. Scratch files under /tmp/opencode. Do not git-commit (the repo has no commits yet; leave that to the user). Reply with a short factual summary (max 15 lines) including measured numbers.`;

const LINT = `Lint policy (bakasync, already in Cargo.toml, clippy.toml, .pre-commit-config.yaml): the workspace must pass cargo fmt --all -- --check and cargo clippy --workspace --all-targets -- -D warnings. Rules: every #[allow(...)] has reason = "..." that says why (not the lint name); no unwrap/expect/todo/dbg/unimplemented in non-test code (return errors, or let-else); no unsafe; modules are foo/mod.rs, never foo.rs beside foo/; casts use try_from or a narrow, reasoned module-level allow in binary-format code only; push_str(&format!()) becomes write! into the String. Layout rules (checked by python3 -I scripts/check-layout.py): no #[cfg(test)] anywhere under src/ (unit tests live in crates/<name>/tests/unit/ with entry main.rs, integration tests in crates/<name>/tests/*.rs, both reach only the public API); no non-generated .rs file over 400 lines (split into foo/mod.rs plus parts); no foo.rs beside foo/. Anything new you write must already satisfy this.`;

const EXEC = `Verify by execution: cargo test for every crate you touch passes, cargo clippy -p <crate> --all-targets -- -D warnings is clean, and the workspace builds. Siblings edit other crates concurrently: re-read a file before editing, keep Cargo.toml edits merge-only, and if a sibling's mid-edit breaks the build outside your files, wait and retry, then report it instead of editing their files.`;

// ---------------------------------------------------------------- Phase 1: hygiene first
const regress = await agent(
  `Hygiene step 1 of 4: fix the two failing tests, per section 3 of ${PLAN} (read the whole plan first). (1) flex-linker inheritance::tests::reads_super_and_interfaces: emitter yields pkg.pkg.IFoo for implements pkg.IFoo inside package pkg; fix the name resolution in crates/abc/src/emitter.rs so an already package-qualified name is never re-prefixed, add an emitter unit test. (2) flex-compiler-core abc_real::basic_loader_pool_strings_subset_of_blessed: our ABC pool has basicLoader/basicLoader, basicLoader/private:enterFrameHandler and event that the blessed ABC lacks; find the emitter change that added them (crates/abc/src/emitter.rs), check against the reference ABC extracted from the binary SDK output for basic-loader (and the other blessed cases and the 10 byte-parity probes the abc-parity agent used: do not regress their byte-identical count 7/10), fix the emitter, or correct the test only if the reference proves the strings are expected; report the evidence. Only touch crates/abc, and tests directly tied to these two failures. Do not run cargo clippy --fix or cargo fmt in this step. Expected end state: cargo test --workspace --no-fail-fast fully green (590+2 passing, 0 failed). ${EXEC} ${BASE}`,
  { phase: 'Regressions', label: 'fix-regressions', model: MODEL },
);

const autofix = await agent(
  `Hygiene step 2 of 4: machine fixes, per section 4.B of ${PLAN}. Run cargo clippy --fix --workspace --all-targets --allow-dirty --allow-no-vcs repeatedly until stable (also cargo fix is NOT needed), then cargo fmt --all, then cargo test --workspace --no-fail-fast. If a machine fix changes behavior (a test fails, or a golden/snapshot moves), revert that hunk by hand and list it in the plan doc. Then re-measure the remaining diagnostics with cargo clippy --workspace --all-targets --message-format=json (dedupe by lint and primary span, as in the plan) and append a table to ${PLAN} section 6 'After autofix' (per crate and lint, remaining count) so the next six agents can start from real numbers. Also create section 7 'Allows added' with an empty markdown table (columns: crate, file, lint, reason) for them to append to. Do not hand-edit anything else in this step. ${EXEC} ${BASE}`,
  { phase: 'Autofix', label: 'autofix', model: MODEL },
);
log('Hygiene steps 1-2 done.');

const RESIDUE_RULES = `Read ${PLAN} fully first (policy, category rules, section 4.D layout rules, section 6 after-autofix counts). For YOUR crates and files only, in this order: (1) move every #[cfg(test)] module out of src/ into crates/<crate>/tests/unit/ (entry tests/unit/main.rs with one mod per topic file, each file at most 400 lines; they are a separate crate and reach only the public API: never make an item pub just for a test, instead drive the same behavior through the public entry point and keep the same assertion; never delete a test, list any tests you merged and why); (2) split every non-generated .rs file over 400 lines (including test files, examples and what you just moved) into a foo/ folder with foo/mod.rs plus parts, no foo.rs beside foo/, no compatibility re-exports (callers import the real path); (3) fix every remaining clippy warning in your crates per the category rules (real fixes first; every #[allow(...)] carries a reason that says why; record each allow you add as a row in the table in ${PLAN} section 7 'Allows added', re-reading the file before appending since other agents append too); (4) done check for your crates: cargo fmt check clean, cargo clippy -p <crates> --all-targets -- -D warnings clean, cargo test -p <crates> green with the same or more tests than before (report the before/after counts of passing tests per crate), and python3 -I scripts/check-layout.py shows no violation inside your files. Generated files are fixed through their generator, never by hand. Do not change behavior: goldens and snapshots stay green. Other agents edit other crates concurrently and sometimes the same crate (abc, flex-mxml/flex-css pairs): re-read a file before editing it, keep Cargo.toml edits merge-only, and when you split a file others may be editing, keep to your assigned files. ${EXEC} ${BASE}`;

const wave1 = await parallel([
  () => agent(`Layout+residue wave 1, agent 1 of 6. Scope: crates/abc/src/emitter.rs and the unit tests that belong to it (emitter.rs is 5351 lines: split into an emitter/ folder by seam: classes, interfaces, functions and bodies, statements, expressions, E4X, pools, namespaces) and its lint residue (casts, too_many_lines, cognitive_complexity, dead code, allow reasons). Another agent in wave 2 owns the rest of the abc crate; touch other abc files only for the minimum wiring (lib.rs mod lines) and do not move merge.rs. ${RESIDUE_RULES}`,
    { phase: 'LayoutWave1', label: 'abc-emitter', model: MODEL }),
  () => agent(`Layout+residue wave 1, agent 2 of 6. Scope: crates/asc-frontend (semantics.rs 3099, parser.rs 2826, lexer.rs 1474, ast.rs 629, typed/type_lattice and the tests/corpus.rs file-level test allows). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave1', label: 'asc-frontend', model: MODEL }),
  () => agent(`Layout+residue wave 1, agent 3 of 6. Scope: crates/flex-linker (link.rs 3033, link_report.rs 1146, define_dedup.rs 965 incl. private_interfaces, movie.rs 918, framework.rs 525, swf_parity.rs 415, inheritance, postlink, resource_bundles). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave1', label: 'flex-linker', model: MODEL }),
  () => agent(`Layout+residue wave 1, agent 4 of 6. Scope: crates/mxmlc-cli (main.rs 2357, movie.rs 1409, staging.rs 1369 with its 20 allows without reason, tests) and crates/golden-harness plus tests/golden.rs (1350 lines: split into topic files under the harness crate's tests/ folder, keeping the golden contract and the corpus format; unreadable_literal and casts per the plan). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave1', label: 'mxmlc-cli-harness', model: MODEL }),
  () => agent(`Layout+residue wave 1, agent 5 of 6. Scope: crates/flex-compiler-core (adapters.rs 1307, lib.rs 1299, generated.rs 1170, resolve.rs 854, prelink.rs 838, tests/). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave1', label: 'flex-compiler-core', model: MODEL }),
  () => agent(`Layout+residue wave 1, agent 6 of 6. Scope: crates/flex-media (fxg.rs 1585, svg.rs 1403, font.rs 912, image.rs 691, transcoder, mp3, pbj, java_hash, swf_symbol; casts in the transcoders get narrow reasoned module-level allows). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave1', label: 'flex-media', model: MODEL }),
]);
log('Layout wave 1 done.');

const wave2 = await parallel([
  () => agent(`Layout+residue wave 2, agent 1 of 4. Scope: crates/abc EXCEPT emitter.rs (already done by the wave 1 agent: re-read the crate first): merge.rs (2406; move to merge/mod.rs plus parts, fold in the existing merge/tests.rs into tests/unit), reader.rs, constant_pool.rs, optimizer.rs, abc.rs, lib.rs, examples/abc_byte_compare.rs (401), tests. ${RESIDUE_RULES}`,
    { phase: 'LayoutWave2', label: 'abc-rest', model: MODEL }),
  () => agent(`Layout+residue wave 2, agent 2 of 4. Scope: crates/flex-mxml (gen.rs 2811, parser.rs 872, skin.rs; unwrap/expect in parser.rs become errors) and crates/flex-css (gen.rs 1674, lib.rs 1409, selector.rs 441, value, matching). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave2', label: 'mxml-css', model: MODEL }),
  () => agent(`Layout+residue wave 2, agent 3 of 4. Scope: crates/flex-as3 (lib.rs 863, binding 612, rewrite 589, managed 574, embed 479, lowering 442, the rest) and crates/flex-config (lib.rs 625, compat.rs 611). ${RESIDUE_RULES}`,
    { phase: 'LayoutWave2', label: 'as3-config', model: MODEL }),
  () => agent(`Layout+residue wave 2, agent 4 of 4. Scope: crates/flex-swc (catalog 624, context 575, digest 477, library, names, archive, tests/compile_inputs.rs 457), crates/flex-swf (roundtrip.rs 640), crates/flex-localization (generator build.rs: fix match_same_arms there, regenerate, keep golden_en and golden_wave1..4 green; unwrap/expect in build.rs) and crates/flex-oem. ${RESIDUE_RULES}`,
    { phase: 'LayoutWave2', label: 'swc-swf-l10n-oem', model: MODEL }),
]);
log('Layout wave 2 done.');

const gate = await agent(
  `Hygiene step 4 of 4: gate. Run python3 -I scripts/check-layout.py, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings and cargo test --workspace --no-fail-fast. Fix whatever remains (cross-crate seams, leftovers, anything the six residue agents missed, duplicated allows), re-run until all three are clean. Review the 'Allows added' table in ${PLAN} section 7: challenge any allow that is really a deferred refactor and fix it when it is cheap; keep the ones with a real reason. Write a final section 8 'Result' to ${PLAN}: before/after counts (2004 diagnostics, 2 failing tests, 78 cfg(test) modules in src, 47 files over 400 lines, 1 foo.rs beside foo/), the four gate commands with their outcomes, total tests passing, allows added per crate. Confirm the passing-tests count is not lower than before (590 plus the repaired two) except for tests documented as merged by the layout agents, and list those. ${EXEC} ${BASE}`,
  { phase: 'Gate', label: 'gate', model: MODEL },
);
log('Hygiene gate done: ' + String(gate).slice(0, 200));

// ---------------------------------------------------------------- Phase 2: unfinished feature work
const FEATURE = `${LINT} ${EXEC} ${BASE}`;
const [mxml, compat] = await parallel([
  () => agent(
    `IMPLEMENT (write the code now; a reply that only plans is a failed task) the MXML completion from plan phase 4 in crates/flex-mxml. The earlier attempt only appended a plan: read section 10 of ${OUT}/spike-mxml-gen.md (the ranked list), then work through it in order, landing code, tests and re-blessed snapshots as you go: (1) descriptor/factory model via a new builder module, (2) event-method shapes, (3) binding 5-arg form, (4) type-directed value emission, (5) nested State content, module branch, fx:Declarations/fx:Library/fx:Definition and other special tags, (6) script placement, interface files, remaining Flex 3 mx: paths, (7) parser error-message parity with Grammar.jj (JavaCC) so MXML rejection diagnostics match the reference. Measure with the keep-generated-actionscript diff for all blessed MXML cases (binary SDK mxmlc -keep-generated-actionscript into /tmp/opencode, never into the repo; baseline total changed lines is 3392 per spike-mxml-gen.md section 9/10) after each step and keep going until the total drops substantially or the remaining items are individually justified in the doc. Never edit generated snapshots by hand: re-bless through the existing test flow and review the diff. Update ${OUT}/spike-mxml-gen.md with before/after per-case line counts. ${FEATURE}`,
    { phase: 'Features', label: 'mxml-completion-impl', model: MODEL }),
  () => agent(
    `IMPLEMENT the integration half of the compat flags (plan phase 6). The earlier attempt delivered a design and a thin model only: flex-config::compat (NamespaceTable, frame label-first and toColon, flexlib/configname/framework resolution, I18n boundary, properties parser) and flex-swc::digest. Read the section 'Phase 6 compat flags' in ${OUT}/spike-config.md first, then wire it end to end: -namespace accumulation through flex-config into the driver and manifest resolution; RSL options (signed .swz, digest verification errors, dynamic RSLs with the reference behavior including the RSL entries in the SWF/link output where applicable) through mxmlc-cli staging and flex-linker; FRM (frames.frame) through movie.rs; +flexlib layering; theme and defaults edge cases; .properties resource bundles through a real I18n slot in the flex-compiler-core driver (implement the slot and the bundle class generation, replacing the thin boundary). Touch crates flex-config, flex-swc, mxmlc-cli (staging.rs, movie.rs only where needed), flex-compiler-core (the I18n slot and its adapter only) and flex-linker (RSL entries only). Validate with new hermetic tests plus comparisons against the reference binary SDK (option-error text, config dump, SWF RSL tags) and report the cases and counts. Update ${OUT}/spike-config.md. ${FEATURE}`,
    { phase: 'Features', label: 'compat-flags-impl', model: MODEL }),
]);
log('Features done.');

const pool = await agent(
  `Plan phase 6 integration pool. Grow the golden corpus beyond the 50 blessed cases: select a curated mustella and frameworks/tests subset from ${SRC} (compile-only cases, spread across AS, MXML, CSS, spark/mx/halo, states, bindings, skins, embeds, RSL options, locales), add them to tests/corpus.tsv and bless them with tests/collect_blessed.sh against the binary SDK (extend that script as needed; keep outputs small and deterministic; keep file sizes of blessed artifacts reasonable). Run every case through mxmlc-cli, classify each failure (emitter / linker / diagnostics / unsupported / reference-rejected) in a table in ${OUT}/integration-pool.md with pass rates per suite. Cheap failures that live in tests or harness code you fix; compiler failures become a ranked list. Keep cargo test --workspace green by marking unsupported cases in an explicit documented skip list, never by weakening assertions. Update the matrix doc ${OUT}/integration-matrix.md. ${FEATURE}`,
  { phase: 'Pool', label: 'integration-pool', model: MODEL },
);

const measure = await agent(
  `Measure and reconcile. Read all doc updates from this run in ${OUT}. Fix cross-crate seams between the agents, then make all four gates clean again: python3 -I scripts/check-layout.py, cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace --no-fail-fast. Re-run the full golden measurement including the new pool cases and rewrite ${OUT}/e2e-status.md: per-case table (exit, stdout, stderr, compiles, loads, tag-stream, link-report, ABC bytes), before/after totals against the previous numbers (exit/stdout/stderr 50/50, compiles 28, loads 28/28, tag-stream 21/28 per swf_parity, link-report exact 0/28, ABC byte-identical 7/10 probes), and a freshly ranked blocker list. Update the status line per phase in ${ROOT}/docs/plan-mxmlc-rs.md (done / partial / not started) based on evidence, and set the status of this plan: ${PLAN} stays as the record. ${FEATURE}`,
  { phase: 'Measure', label: 'measure', model: MODEL },
);

return { regress, autofix, wave1, wave2, gate, mxml, compat, pool, measure };
