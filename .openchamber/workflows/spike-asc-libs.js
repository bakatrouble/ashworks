export const meta = {
  name: 'spike-asc-libs',
  description: 'Evaluate lexer/parser crates for asc-frontend (logos/pest/lalrpop/chumsky/nom)',
  phases: ['LibEval'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const OUT = ROOT + '/docs/workflow';

// The asc frontend is fully hand-rolled (lexer.rs + recursive-descent
// parser.rs, ~107 Java node types). This spike answers: should it stay that
// way? Evaluate dedicated lexer/parser crates against the hard ASC bits and
// recommend keep-hand-rolled vs adopt, with a throwaway prototype proving it.
const [libEval] = await parallel([
  () =>
    agent(
      `Spike lexer/parser crates for the ASC frontend and recommend. Read ${OUT}/spike-asc.md and ${OUT}/inventory-asc.md plus the current hand-rolled code in ${ROOT}/crates/asc-frontend/src/{lexer,ast,parser}.rs FIRST. Candidates: 'logos' (lexer), 'pest', 'lalrpop', 'chumsky', 'nom' for the parser (plus any 2026 alternative you find worth one line). Judge each against the proven-hard ASC bits: (1) regex-vs-division disambiguation needing lexer state (mirror of Scanner.slash_state), (2) ASI newline tracking (followsLineTerminator), (3) E4X XML literals embedding expressions, (4) error recovery with line/column for 107 node types, (5) mapping output onto the existing AST without rewriting it. Build ONE throwaway prototype (example or scratch crate, NOT in crates/asc-frontend/src) proving the top pick handles (1)+(2) on 5 tricky snippets; delete-or-clearly-mark it as throwaway. Do NOT rewrite asc-frontend. Write the verdict + comparison table + prototype results to ${OUT}/spike-asc-libs.md and reply a 15-line summary (per-crate verdict, recommendation with reason, prototype pass/fail, what would change in asc-frontend if adopted).`,
      { phase: 'LibEval', label: 'asc-libs', model: 'opencode-go/muse-spark-1.3-contributor' },
    ),
]);
log('LibEval done: lexer/parser crate verdict for asc-frontend.');

return { libEval };
