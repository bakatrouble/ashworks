export const meta = {
  name: 'coverage-parity-fabricate',
  description: 'Half 1 of coverage-guided parity: JaCoCo baseline of the Java compiler plus scope list, then fabricate inputs per area that add coverage (touches only tests/coverage, tests/fabricated, docs; safe next to code-editing runs)',
  phases: ['Baseline', 'Fabricate'],
};

const ROOT = '/home/user/dev/flex-sdk-rs';
const SRC = ROOT + '/apache-flex-sdk-4.16.1-src';
const FLEX_HOME = '/home/user/Applications/apache-flex-sdk-4.16.1-bin';
const OUT = ROOT + '/docs/workflow';
const FAB = ROOT + '/tests/fabricated';
const MODEL = 'opencode-go/muse-spark-1.3-contributor';

const BASE = `Project rules: reference compiler is the binary SDK at ${FLEX_HOME} (never ant-build); Java sources at ${SRC}. Hand-rolled emitters, no template engine, quick-xml 0.42 only, Ruffle swf crate for SWF. No visual testing. Never weaken or delete tests or golden assertions. Never use pkill -f; kill your own processes by exact PID. Never guess or invent URLs: if you must download something (JaCoCo), find the official project page through a web search, cite the source link in your doc, and download into /tmp/opencode (or ~/tmp/coverage). Scratch under /tmp/opencode. Do not git-commit. Reply with a short factual summary (max 15 lines) with measured numbers.`;

const LINT = `Everything you add to the repo must satisfy the repo lint and layout policy (docs/workflow/clippy-fix-plan.md): cargo fmt clean, cargo clippy --workspace --all-targets -- -D warnings clean, no #[cfg(test)] under src/ (unit tests in tests/unit/), no non-generated .rs file over 400 lines, every #[allow] has a reason. Python helper scripts are stdlib-only, PEP 723 style with uv run --script where they need anything else, and each stays under 400 lines.`;

// ------------------------------------------------------------------ Baseline
const [baseline, scope] = await parallel([
  () =>
    agent(
      `Measure the reference compiler with JaCoCo. (1) Obtain JaCoCo: check ~/.m2 and the system first (none was found on this box); otherwise find the official release through a web search and cite the page you used. (2) The binary SDK jars have LineNumberTable (checked on compiler.jar), so line and branch coverage work. Use a JVM JaCoCo supports with this SDK (java-8, 11, 17 and 21 are installed under /usr/lib/jvm; pick one that runs ${FLEX_HOME}/bin/mxmlc correctly, verify with -version). Instrument by -javaagent through JAVA_TOOL_OPTIONS or a wrapper script (do not modify the SDK; create wrapper scripts under ${ROOT}/tests/coverage/ with a README). (3) Run every case in tests/corpus.tsv (the 50 blessed cases; see tests/collect_blessed.sh for how the reference is invoked, and reuse its normalization), plus the 42 AS3 samples in ~/tmp/flex-samples/as3, each into its own jacoco exec file in /tmp/opencode/cov/exec, then merge them. (4) Produce a report with the JaCoCo CLI: per-package and per-class line and branch coverage as CSV, plus the HTML for browsing (HTML stays in /tmp/opencode, not in the repo). (5) Write ${OUT}/coverage-baseline.md: method, JVM and JaCoCo versions, commands (reproducible: a single script tests/coverage/measure.sh taking a directory of cases or a corpus file and printing the CSV path), per-package table (flex2.compiler.mxml, flex2.compiler.as3, flex2.compiler.css, flex2.compiler.media, flex2.compiler.swc, flex2.compiler.io, flex2.linker, flex2.tools, macromedia.asc.*, adobe.abc, flash.swf.*, the localization/config packages), top 40 least-covered classes by uncovered lines, and the 20 biggest uncovered methods in in-scope packages. Also dump the machine-readable CSV into ${ROOT}/tests/coverage/baseline.csv (small). ${LINT} ${BASE}`,
      { phase: 'Baseline', label: 'jacoco-baseline', model: MODEL },
    ),
  () =>
    agent(
      `Decide the coverage scope. Classify the Java compiler code (modules/compiler, modules/asc, modules/swfutils, modules/swfutils, abc, the config classes; list the exact source roots by looking at the tree under ${SRC}/modules) into in-scope for mxmlc parity, out of scope with a reason (web tier and server code, compc/asdoc/fcsh/fdb/optimizer tools, AS2 migration warnings, OEM API, platform-specific font managers, dead code), and unknown. Use static evidence only: javap and jdeps on the binary jars in ${FLEX_HOME}/lib, grep for entry points from flex2.tools.Mxmlc main, and class dependencies; do not guess. Write ${OUT}/coverage-scope.md with a table per package (class count, source lines, classification, reason) and a short methodology; write the same classification as a CSV to ${ROOT}/tests/coverage/scope.csv (package,classification,reason). Keep every entry justified, the list is reviewed by the owner. ${LINT} ${BASE}`,
      { phase: 'Baseline', label: 'coverage-scope', model: MODEL },
    ),
]);
log('Baseline done.');

// ------------------------------------------------------------------ Fabricate
const FAB_RULES = `Read ${OUT}/coverage-baseline.md, ${OUT}/coverage-scope.md, tests/coverage/README, tests/coverage/measure.sh and tests/collect_blessed.sh first. Your job: FABRICATE inputs for your area that make the reference compiler (binary SDK, under JaCoCo) execute code paths the baseline does not cover, and keep only inputs that add coverage. Method: (1) look at the uncovered classes and methods of your area in the baseline CSV and read the Java source to see which input features reach them; (2) write a deterministic, seeded generator (stdlib Python, under ${FAB}/<area>/gen/ , each file under 400 lines) producing small valid AND deliberately invalid inputs (each invalid input aims at one specific diagnostic or branch); (3) run each generated input through the reference with the JaCoCo wrapper, record incremental coverage, and keep an input only if it covers lines/branches nothing earlier covered (greedy, order recorded); keep at most 300 inputs for your area and keep each input small (the corpus is checked into the repo: inputs and a compact expected-fingerprint per input, never SWF bytes: exit code, normalized stdout and stderr with paths masked, SWF tag-name sequence with per-tag payload sizes, SHA-256 of the link-report after normalization; regenerate script included so expectations can be re-blessed from the reference); (4) store under ${FAB}/<area>/cases/<id>/ with a cases.tsv index (id, command line, expected fingerprint file, coverage delta lines); (5) re-measure the whole area and write ${OUT}/fabricated-<area>.md: generator design, coverage before and after per package of your area (target: close at least half of the uncovered in-scope lines of your area, or list why the rest cannot be reached), kept-input count, and what remains uncovered with reasons. Do not touch crates/ (the port) in this phase, only ${FAB}, tests/coverage and docs. Do not modify tests/corpus.tsv or tests/blessed. ${LINT} ${BASE}`;

// Three batches of two: the box is shared with a code-editing run, keep the load low.
const fab = [];
fab.push(...await parallel([
  () => agent(`Fabrication agent 1 of 6, area 'as3': ASC lexer, parser and semantics: language features (classes, interfaces, namespaces, packages, generics/Vector, E4X, regex, getters/setters, static/final/override/dynamic, metadata, includes, config constants, use namespace, labels, try/catch/finally, switch, for-in/for-each, closures, type coercions) and one invalid input per distinct diagnostic (type errors, undefined symbols, duplicate definitions, access-modifier violations, override mismatches, interface unimplemented methods, syntax errors). Pure AS3 compile inputs (target a .as file with a main class, minimal -target-player/-use-network flags). ${FAB_RULES}`,
    { phase: 'Fabricate', label: 'fab-as3', model: MODEL }),
  () => agent(`Fabrication agent 2 of 6, area 'mxml': MXML compiler: components (mx, spark, fx), states and transitions, bindings (all shapes: expression, two-way, function-return, array elements, XML watchers), Script/Metadata/Declarations/Style/Library/Definition/Private tags, id and attribute type handling (Boolean/Number/Array/Object/Class/Function/Embed/ClassReference), skins and skin parts, itemRenderers and inline components, event handlers, custom namespaces and manifests, and invalid MXML (one per distinct Grammar.jj and compiler diagnostic). ${FAB_RULES}`,
    { phase: 'Fabricate', label: 'fab-mxml', model: MODEL }),
]));
log('Fabrication batch 1 of 3 done.');
fab.push(...await parallel([
  () => agent(`Fabrication agent 3 of 6, area 'css-media': CSS compiler (selectors, type/class/id/descendant/pseudo selectors, namespaces, @media, @font-face, ClassReference, Embed(), property values and units, invalid CSS) and media transcoders (fabricate assets with Python stdlib or the tools on the box: PNG/JPEG/GIF images, SVG with gated and ungated constructs, MP3, TTF/OTF via system fonts, FXG, binary data, SWF symbols with Embed source/symbol/mimeType/scaleGridTop... attributes, embedAsCFF, fontName, unicodeRange, invalid embeds). Keep fabricated assets tiny. ${FAB_RULES}`,
    { phase: 'Fabricate', label: 'fab-css-media', model: MODEL }),
  () => agent(`Fabrication agent 4 of 6, area 'cli-config': command line and configuration: the full option matrix of mxmlc (every option in mxmlc -help list details, values valid and invalid, combinations, repeated options, append operators +=, option abbreviations, bad option errors, missing values, -load-config chains, flex-config.xml layering, +configname=air, -dump-config, -version, -help topics, -locale, -define, -keep-all-type-selectors, -warnings and -strict toggles, -compiler.* sections). ${FAB_RULES}`,
    { phase: 'Fabricate', label: 'fab-cli-config', model: MODEL }),
]));
log('Fabrication batch 2 of 3 done.');
fab.push(...await parallel([
  () => agent(`Fabrication agent 5 of 6, area 'link-swc': SWC, library and linker behavior: -library-path, -external-library-path, -include-libraries, -include-classes, -include-sources, -source-path combos and conflicts, -frames.frame, -use-network, RSL options (-runtime-shared-library-path, -static-link-runtime-shared-libraries, digests, signed), -link-report and -size-report, -load-externs, -externs, -raw-metadata, -metadata.* options, -default-size and friends, -theme, multiple targets/roots and error cases (missing library, duplicate definition across libraries, circular dependency, bad SWC); fabricate small SWCs with the compc of the binary SDK from the fabricated inputs when needed (store the sources, not the SWC when it is large). ${FAB_RULES}`,
    { phase: 'Fabricate', label: 'fab-link-swc', model: MODEL }),
  () => agent(`Fabrication agent 6 of 6, area 'mutation': mutation and recovery paths: token-level and structure-level mutation (delete, duplicate, swap, truncate, inject unbalanced braces/quotes/tags, bad escapes, bad unicode, BOM, CRLF, deep nesting, huge identifiers, empty files, binary garbage) of the existing corpus inputs (the 50 blessed cases, the 42 AS3 samples, and the files under ${FAB} written by the other fabrication agents once they appear: read what is there) to reach parser and lexer error recovery, error-limit and warning paths, and diagnostics formatting (line/column, excerpts, carets). Keep one kept input per distinct diagnostic text and per newly covered line group. ${FAB_RULES}`,
    { phase: 'Fabricate', label: 'fab-mutation', model: MODEL }),
]));
log('Fabrication batch 3 of 3 done.');



return { baseline, scope, fab };
