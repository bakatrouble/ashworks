export const meta = {
  name: 'port-mxmlc-rs4-finish',
  description: 'ASC gaps + CSS finish + LinkAndParity (extends stopped rs3 run, reads disk)',
  phases: ['FrontendsFinish', 'LinkAndParity'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = '/home/user/dev/flex-sdk-rs/apache-flex-sdk-4.16.1-src';
const FLEX_HOME = '/home/user/Applications/apache-flex-sdk-4.16.1-bin';
const OUT = ROOT + '/docs/workflow';

// Continues the stopped port-mxmlc-rs3-frontends run (asc/abc/mxml notes done,
// css code partial without its note, LinkAndParity never ran). Every agent
// reads state from disk — nothing is redone from scratch.
const [ascGaps, cssFinish] = await parallel([
  () =>
    agent(
      `Extend the asc-frontend spike to cover its gaps. A partial spike already exists on disk — read ${OUT}/spike-asc.md plus the current code in ${ROOT}/crates/asc-frontend/src/{lexer,ast,parser}.rs FIRST and extend it, do NOT restart. Read ${OUT}/inventory-asc.md for the Java side. Gaps to close, in order: (1) regex literals (regex-vs-division disambiguation, mirror Scanner), (2) E4X XML literals (LiteralXML — currently explicit errors), (3) remaining Java node types (~40/107 covered; work through LiteralVector/Box/Coerce/pragmas/namespace defs next, Binary* ABC-bridge and Error* nodes last). Add fixtures per gap (extend parser::tests::fixture_*), keep 'cargo test -p asc-frontend' green and clippy clean. Update ${OUT}/spike-asc.md coverage table + gaps section, reply 15-line summary (nodes covered/total, new fixtures, remaining gaps).`,
      { phase: 'FrontendsFinish', label: 'asc-gaps', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
  () =>
    agent(
      `Finish the stopped flex-css spike. Partial code exists on disk — read ${ROOT}/crates/flex-css/src/{lib,model,selector,value,matching}.rs FIRST and complete it, do NOT restart. Read ${OUT}/inventory-compiler.md for the Java side (${SRC}/modules/compiler/src/java/flash/css/StyleParser.java + flex2/compiler/css/). It should be a tokenizer-to-rules layer on 'cssparser' 0.38 + 'parcel_selectors' (no lightningcss transformer), covering the Flex CSS subset used by basicTests CSS fixtures. Finish the implementation, unit tests, keep clippy clean, then WRITE the missing ${OUT}/spike-css.md (subset, deviations, coverage). Reply 15-line summary (coverage, fixtures, gaps).`,
      { phase: 'FrontendsFinish', label: 'css-finish', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('FrontendsFinish done: asc gaps closed, css completed.');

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
  frontendsFinish: [ascGaps, cssFinish],
  linkAndParity: [linkerMedia, optimizerLocales, integration],
};
