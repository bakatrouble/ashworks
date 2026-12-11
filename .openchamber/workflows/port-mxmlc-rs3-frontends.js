export const meta = {
  name: 'port-mxmlc-rs3-frontends',
  description: 'Frontends + LinkAndParity after corrected swf/swc spikes (reads notes from disk)',
  phases: ['Frontends', 'LinkAndParity'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const FLEX_HOME = '/home/user/Applications/apache-flex-sdk-4.16.1-bin';
const OUT = ROOT + '/docs/workflow';

// Continues the stopped port-mxmlc-rs2 run (Inventory+Harness+Foundations done).
// Agents take context from the note files on disk, NOT from baked answers, so
// the corrected spike-swf.md / spike-swc.md (fix-swf-swc-spikes run) are picked
// up. Approve + run fix-swf-swc-spikes FIRST, then this workflow.
const [frontAsc, frontAbc, frontMxml, frontCss] = await parallel([
  () =>
    agent(
      `Extend the asc-frontend spike to cover its gaps. A partial spike already exists on disk — read ${OUT}/spike-asc.md plus the current code in ${ROOT}/crates/asc-frontend/src/{lexer,ast,parser}.rs FIRST and extend it, do NOT restart. Read ${OUT}/inventory-asc.md for the Java side. Gaps to close, in order: (1) regex literals (regex-vs-division disambiguation, mirror Scanner), (2) E4X XML literals (LiteralXML — currently explicit errors), (3) remaining Java node types (~40/107 covered; work through LiteralVector/Box/Coerce/pragmas/namespace defs next, Binary* ABC-bridge and Error* nodes last). Add fixtures per gap (extend parser::tests::fixture_*), keep 'cargo test -p asc-frontend' green and clippy clean. Update ${OUT}/spike-asc.md coverage table + §5 gaps, reply 15-line summary (nodes covered/total, new fixtures, remaining gaps).`,
      { phase: 'Frontends', label: 'spike-asc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike abc encode/decode. Read ${OUT}/inventory-asc.md, ${OUT}/spike-swf.md (corrected against real binaries — prefer it over any stale summary), and ${OUT}/scaffold.md first. Then read ${SRC}/modules/asc/src/java/macromedia/abc/ (ConstantPool, Encoder/Decoder, BytecodeBuffer) and adobe/abc/GlobalOptimizer at high level only. In ${ROOT}/crates/abc: implement constant-pool + encode/decode round-trip against bytes extracted from flex-swf DoAbc2 tags; DO NOT port GlobalOptimizer (design doc + flag only). Write format notes + optimizer plan to ${OUT}/spike-abc.md, reply 15-line summary (round-trip %, optimizer risks).`,
      { phase: 'Frontends', label: 'spike-abc', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-mxml grammar. Read ${OUT}/inventory-compiler.md and ${OUT}/scaffold.md first. Then read ${SRC}/modules/compiler/src/java/flex2/compiler/mxml/Grammar.jj as the spec plus dom/builder/analyzer layout and gen/ emitters. In ${ROOT}/crates/flex-mxml: implement Grammar.jj subset parser (pest/lalrpop/nom, your pick with reason) producing DOM for 5 minimal MXML fixtures; no codegen yet (text-dump AST golden tests only). Write grammar coverage + crate choice to ${OUT}/spike-mxml.md, reply 15-line summary.`,
      { phase: 'Frontends', label: 'spike-mxml', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Spike flex-css on cssparser. Read ${OUT}/inventory-compiler.md and ${OUT}/scaffold.md first. Then read ${SRC}/modules/compiler/src/java/flash/css/StyleParser.java + flex2/compiler/css/. In ${ROOT}/crates/flex-css: implement tokenizer-to-rules layer on 'cssparser' 0.38 + 'parcel_selectors' for selector matching (no lightningcss transformer), covering the Flex CSS subset used by basicTests CSS fixtures with unit tests. Write subset + deviations to ${OUT}/spike-css.md, reply 15-line summary.`,
      { phase: 'Frontends', label: 'spike-css', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('Frontends done: asc, abc, mxml, css spikes.');

const [linkerMedia, optimizerLocales, integration] = await parallel([
  () =>
    agent(
      `Spike flex-linker + flex-media wiring. Read ${OUT}/inventory-swf-media.md, ${OUT}/spike-swf.md and ${OUT}/spike-swc.md (both corrected against real binaries in ${FLEX_HOME} — prefer them), and ${OUT}/scaffold.md first. Then read ${SRC}/modules/compiler/src/java/flex2/linker/ (LinkerAPI, ConsoleApplication, FlexMovie), flex2/tools/PreLink + PostLink, compiler/media/*Transcoder + fxg/FlexFXG2SWFTranscoder. In ${ROOT}/crates/flex-linker + crates/flex-media: wire stub link (SWF from flex-swf + SWC lookup from flex-swc + placeholder ABC) producing a loadable SWF for one minimal fixture; document transcoder order (fonts/images/MP3/SVG/FXG via ttf-parser/image/nanomp3/usvg per ${ROOT}/docs/plan-mxmlc-rs.md 1.2) without full parity. Write link order + gaps to ${OUT}/spike-linker.md, reply 15-line summary.`,
      { phase: 'LinkAndParity', label: 'spike-linker', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Plan optimizer + locales + compat flags (design only, minimal code). Read ${OUT}/spike-abc.md and ${OUT}/spike-l10n.md first. Then read ${SRC}/modules/asc/src/java/adobe/abc/GlobalOptimizer.java headers + flex2/compiler/common/FontsConfiguration + NamespacesConfiguration + RSL/FRM options. Write ${OUT}/plan-optimizer-locales.md: GlobalOptimizer fidelity risks + off-by-default flag plan, remaining locales rollout order, fontswf/digest/swcdepends helpers needed for parity, -locale/-namespace/RSL/+flexlib edge cases. Implement at most the -optimize flag wiring. Reply 15-line summary.`,
      { phase: 'LinkAndParity', label: 'plan-optimizer', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Own golden-parity integration. Blessed reference is the binary SDK at ${FLEX_HOME} (FLEX_HOME; bin/mxmlc verified working) — never an ant build. Read ${OUT}/inventory-corpus.md, ${OUT}/reference-build.md, ${OUT}/scaffold.md, ${OUT}/spike-config.md first. Expand ${ROOT}/tests/golden.rs: curated ~50-file corpus (compile-only first), blessed outputs from the binary SDK's bin/mxmlc (exit code/stdout normalized/output bytes/link-report), doc/allow-listed diffs, cargo fuzz seeds for MXML + ASC scanner. Do NOT reimplement crates; test harness + corpus + CI sketch only. Write coverage matrix to ${OUT}/integration-matrix.md, reply 15-line summary (corpus size, harness commands, gaps).`,
      { phase: 'LinkAndParity', label: 'integration', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('LinkAndParity done: linker spike, optimizer plan, integration harness.');

return {
  frontends: [frontAsc, frontAbc, frontMxml, frontCss],
  linkAndParity: [linkerMedia, optimizerLocales, integration],
};
