export const meta = {
  name: 'implement-phase6',
  description: 'Close the to-do plan tasks through phase 6: ASC semantics + ABC parity, MXML completion, asset transcoders, link-report/tag-stream parity, flex-as3 lowering, locales, compat flags, integration pool',
  phases: ['Foundations', 'Dependent', 'Pool', 'Measure'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const OUT = ROOT + '/docs/workflow';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const RULES = `Ground rules: start by reading ${OUT}/e2e-status.md (case table + ranked blockers), ${ROOT}/docs/plan-mxmlc-rs.md and the spike docs named in your task; the codebase is the source of truth, extend it, do not restart. Work only in the crates/files named in your task; up to 5 siblings edit other areas concurrently, so re-read a file before editing it, make Cargo.toml edits merge-only, and add new modules instead of rewriting shared ones. Do NOT change tests/corpus.tsv, tests/blessed or golden assertions during this phase (only the Pool phase grows the corpus). Hand-rolled emitters, no template engine, quick-xml 0.42 only, Ruffle swf crate for SWF, no new XML crates. Reference is the binary SDK at /home/user/Applications/apache-flex-sdk-4.16.1-bin (FLEX_HOME; never ant-build); Java sources at ${SRC}. Never weaken golden assertions; mark unsupported cases explicitly. No visual testing. Verify by execution: cargo test for every crate you touch passes with clippy clean and the workspace still builds (if a sibling's mid-edit breaks the build outside your files, wait and retry, then report it; do not fix their files). Scratch files under /tmp/opencode. Do not git-commit. Append status, coverage and remaining gaps to the doc named in your task and reply with a short factual summary (max 15 lines), including measured numbers.`;

const [semantics, mxmlDone, assets, report, locales, compat] = await parallel([
  () =>
    agent(
      `Plan phase 3 completion. In crates/asc-frontend (semantics.rs) and crates/abc: type lattice and assignability, flow typing for var/param receivers, cross-unit analysis instead of per-unit isolation (a shared symbol table across units through a trait boundary), UpperCamel bare calls and new X() as call; expose the typed information the flex-as3 lowering will need through a documented public API (a sibling task starts on it right after you finish: land the API early and note it in the doc). Then compare emitted ABC BYTES, not only structure counts, with ABC extracted from the binary SDK for the sample and blessed compiling cases; classify and fix the top byte-level deviations (pool ordering, method body shapes, trait ordering, metadata pool, playerglobal base-class linkage). Report byte-identical ABC count before and after. Update ${OUT}/spike-asc.md and ${OUT}/spike-abc.md. ${RULES}`,
      { phase: 'Foundations', label: 'asc-semantics-abc-parity', model: MODEL },
    ),
  () =>
    agent(
      `Plan phase 4 MXML completion in crates/flex-mxml (gen.rs and the parser). Remaining gaps: the descriptor/factory model (the bulk of the changed lines in the keep-generated-actionscript diff recorded in ${OUT}/spike-mxml-gen.md), nested State content, module branch, fx:Declarations/fx:Library/fx:Definition and other special tags, event-method shapes, binding 5-arg form, type-directed value emission, script placement, interface files, remaining Flex 3 mx: paths; plus parser error-message parity with Grammar.jj (JavaCC) so MXML rejection diagnostics match the reference. Re-run the keep-generated-actionscript diff for all blessed MXML cases (into /tmp/opencode, never the repo) and report per-case changed-line counts before and after (previous total: 3392). Update ${OUT}/spike-mxml-gen.md. ${RULES}`,
      { phase: 'Foundations', label: 'mxml-completion', model: MODEL },
    ),
  () =>
    agent(
      `Plan phase 5 transcoders and asset tags (top blocker in e2e-status.md). In crates/flex-media and the asset-emission modules of crates/flex-linker (do not touch link_report.rs; a sibling owns it): complete the transcoder path so Embed-driven assets produce the reference tags: DefineBinaryData, DefineShape/DefineSprite for SVG and FXG (FlexFXG2SWFTranscoder port), bitmaps, fonts, sounds, ExportAssets and the frame-2 SymbolClass wiring, plus the Java-hash _class_embed_css_* generated-unit names (port the hash exactly from the Java sources so the 12 missing generated names appear). Close the SVG gated constructs where feasible (clipPath, mask, filter, pattern), font align zones and system font lookup, remaining FlexMovie/ConsoleApplication parity and PostLink passes. Validate on the blessed compiling cases that carry assets: tag-name sequence plus per-tag payload sizes vs blessed; report counts before and after (previous: tag-stream 2/28). Update ${OUT}/media-wiring.md and ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Foundations', label: 'assets-transcoders', model: MODEL },
    ),
  () =>
    agent(
      `Plan phase 5 link-report parity. In crates/flex-linker/src/link_report.rs (plus inheritance.rs, resource_bundles.rs) and the mxmlc-cli link-report plumbing only: close the remaining shape gaps from ${OUT}/e2e-status.md and spike-linker.md section 9: size units (local sizes in the reference's ABC bytes), ordering, RB/generated-unit scripts, per-use dep details, symbol-hop deps, CSS/MXML naming, closure roots for the failing cases, and the optimizedsize attribute (stays on the explicit allow-list). Do not edit movie.rs, link.rs, postlink.rs or flex-media (siblings). Use the parity harness mxmlc-cli/tests/link_report_parity.rs on all 28 compiling cases; report exact and structural counts before and after (previous: 0/28 and 0/28) with the first divergence per failing case. Update ${OUT}/spike-linker.md. ${RULES}`,
      { phase: 'Foundations', label: 'link-report-shape', model: MODEL },
    ),
  () =>
    agent(
      `Plan phase 6 locales. Per ${OUT}/plan-optimizer-locales.md and ${OUT}/spike-l10n.md: roll out the remaining locales in crates/flex-localization in the four waves (wave 1 de/ja CLI errors, wave 2 Romance core, wave 3 CJK/Cyrillic, wave 4 da/fi/nb/sv tail); en-only bundles are never vendored; catalogs come from the SDK sources and binary SDK jars, loaded the same way as the en catalog (740 entries). Add -locale handling coverage: {locale} expansion 0/1/N, locale-specific CLI error text parity with the reference run under each locale where the binary SDK supports it. Tests per wave; report entries per locale and parity checks run. Update ${OUT}/spike-l10n.md. ${RULES}`,
      { phase: 'Foundations', label: 'locales', model: MODEL },
    ),
  () =>
    agent(
      `Plan phase 6 compat flags. In crates/flex-config, crates/flex-swc (rsl/digest parts) and crates/mxmlc-cli/src/staging.rs only: -namespace accumulation, RSL signed .swz and digest errors, dynamic RSLs (today warned and linked static; implement the reference behavior including the RSL entries in the SWF/link output where applicable), FRM (frames.frame label-first, toColon normalization, BadFrameParameters on fewer than 2 args), +flexlib layering, theme and defaults edge cases, and .properties resource bundles (add the missing I18n slot to the driver only through a thin trait boundary and note it for the owner of flex-compiler-core). See ${OUT}/plan-optimizer-locales.md section 4, spike-config.md, spike-swc.md. Validate with new hermetic tests plus the reference binary SDK for option-error text and config-dump parity (mxmlc-cli --dump-config style comparisons); report the cases and counts checked. Update ${OUT}/spike-config.md. ${RULES}`,
      { phase: 'Foundations', label: 'compat-flags', model: MODEL },
    ),
]);
log('Foundations done.');

const [lowering, parity] = await parallel([
  () =>
    agent(
      `Plan phase 4 flex-as3 real lowering. Read the semantics API the sibling just landed (${OUT}/spike-asc.md newest section) first. In crates/flex-as3 and the lowering step in crates/flex-compiler-core adapters (asc to as3): replace the summary-string bodies and the skeletal lowering with real lowering from the asc-frontend AST (typed), so Bindable/binding/Managed/Embed/Style/HostComponent/SkinPart/Signature passes emit real method bodies and rewrites that flow through the abc emitter. Verify with before/after fixtures per pass AND by compiling the blessed AS/MXML cases whose generated code exercises each pass and comparing ABC structure (and bytes where the sibling made that possible) against the reference. Update ${OUT}/spike-as3-ext.md. ${RULES}`,
      { phase: 'Dependent', label: 'as3-real-lowering', model: MODEL },
    ),
  () =>
    agent(
      `Plan phase 5 SWF output parity, final stretch. With asset tags and link-report fixes from the Foundations phase landed, drive tag-stream and byte parity over the corpus: measure the 28 compiling blessed cases (tag names plus payload sizes plus payload bytes), fix the top remaining divergences in crates/flex-linker (movie.rs, link.rs, postlink.rs) and mxmlc-cli movie.rs, and write the explicit allow-list of accepted differences (volatile compile-date/build stamps masked, optimizer-dependent ABC bytes until the optimizer exists) as a small documented table in code with a test that fails on any new difference. Report byte-identical, tag-stream-identical and allow-listed counts before and after (previous: tag-stream 2/28). Update ${OUT}/spike-linker.md and ${OUT}/e2e-status.md section on parity only. ${RULES}`,
      { phase: 'Dependent', label: 'swf-output-parity', model: MODEL },
    ),
]);
log('Dependent phase done.');

const pool = await agent(
  `Plan phase 6 integration pool. Grow the golden corpus beyond the 50 blessed cases: select a curated mustella and frameworks/tests subset from ${SRC} (compile-only cases, spread across AS, MXML, CSS, spark/mx/halo, states, bindings, skins, embeds, RSL options, locales), add them to tests/corpus.tsv and bless them with tests/collect_blessed.sh against the binary SDK (extend ${ROOT}/tests/collect_blessed.sh as needed; keep outputs small and deterministic). Run all of them through mxmlc-cli, classify each failure (emitter / linker / diagnostics / unsupported / reference-rejected) in a table in ${OUT}/integration-pool.md with pass rates per suite, and fix cheap failures you find only if they live in tests or harness code; leave compiler failures as a ranked list. Keep cargo test --workspace green by marking unsupported cases explicitly (documented skip list), never by weakening assertions. ${RULES}`,
  { phase: 'Pool', label: 'integration-pool', model: MODEL },
);

const measure = await agent(
  `Measure and reconcile. Read all doc updates from this run in ${OUT}, fix cross-crate seams between the agents (compile errors, API mismatches, duplicated logic), and make cargo test --workspace and cargo clippy --workspace --all-targets clean (fix real warnings, no allow(...) shortcuts). Re-run the full golden measurement including the new pool cases and rewrite ${OUT}/e2e-status.md: per-case table (exit, stdout, stderr, compiles, loads, tag-stream, link-report, ABC bytes), before/after totals against the previous numbers (exit/stdout/stderr 50/50, compiles 28, loads 28/28, tag-stream 2/28, link-report 0/28), and a freshly ranked blocker list. Also update docs/plan-mxmlc-rs.md with a short status line per phase (done, partial, not started) based on evidence. Do not weaken assertions. ${RULES}`,
  { phase: 'Measure', label: 'measure', model: MODEL },
);

return { semantics, mxmlDone, assets, report, locales, compat, lowering, parity, pool, measure };
