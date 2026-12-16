# Blessed golden outputs

Per-case reference artifacts from the **binary** Apache Flex SDK 4.16.1
(`$FLEX_HOME/bin/mxmlc`, build 20171115) live in `cases/<name>/`:

- `spec.json` — case metadata: tier/kind/src, blessed exit code, artifact
  hashes, SWF volatile-window map. Written by `tests/collect_blessed.sh`.
- `stdout.txt` / `stderr.txt` — normalized reference console output.
- `link-report.xml` — normalized link-report (`mxmlc` emits one even for
  failed compiles, so every case has one).
- `output.swf` — reference SWF bytes (only on exit 0: 28 cases). Compared as
  decompressed payload after masking (see below), never byte-for-byte:
  the SDK embeds a compile date plus a slow-varying multi-byte timestamp at a
  stable offset, and zlib re-compression wobbles by ±bytes.

## Normalizations (see `ALLOWED_DIFFS` in `tests/golden.rs`)

`PATHS`, `LINK-MOD`, `LINK-DEP-ORDER`, `EMBED-MANGLED-HASH`,
`STDOUT-SIZE`, `SWF-DATE`, `LINE-ENDINGS`. Anything else is a hard
mismatch.

## Regenerating

```sh
export FLEX_HOME=/home/user/Applications/apache-flex-sdk-4.16.1-bin
export PLAYERGLOBAL_HOME=$FLEX_HOME/frameworks/libs/player
bash tests/collect_blessed.sh [--rebless]
```

Each case compiles until **5 runs agree** after canonicalization (up to 12
attempts); the earliest agreeing run is blessed, the rest feed the SWF
volatile-window detector (cap: 24 bytes — the volatile field is a
slow-varying multi-byte timestamp, so each detected window is margined;
else the collector refuses and the case needs investigation). Extras are
recorded as `bless_attempts` / `bless_flake_runs` in `spec.json`, and
odd-run reports are kept as `flake-<run>.xml` evidence (never compared).
Odd runs also cover the reference's rare third nondeterminism class
(link-report order beyond canonicalization; ~2 case-batches in 50).
