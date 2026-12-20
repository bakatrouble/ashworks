# ash-transplant

Replaces classes inside an existing SWF with freshly compiled versions,
without decompiling or re-importing the whole file. It is the fast path of
the rebuild loop: `mxmlc` recompiles only the changed `.as` files,
`ash-transplant` merges the resulting ABC bytecode into the app SWF, and
everything outside the touched `DoABC2` tags stays byte-for-byte as it was.

It replaces FFDec's `-importScript` for this job. FFDec stays as the
fallback when `ash-transplant` reports a valve (exit code 3).

This crate is an FFDec-derived port and is licensed LGPL-3.0-or-later
(see `LICENSE`); every source file carries an
`SPDX-License-Identifier: LGPL-3.0-or-later` header. It is the only LGPL
crate in this workspace. It depends on the workspace's Apache-2.0 crates
(`abc` in production code for opcode and pool-kind constants,
`flex-swf` for raw-tag container passthrough, `swf-inspect` for
the symbolic dump adapter);
no Apache-2.0 crate depends on it.

## Usage

```text
ash-transplant --app APP.SWF --main NAME \
         --replace OUT.SWF[:com.foo.Bar] [--replace ...] \
         -o PATCHED.SWF
```

| Flag | Meaning |
|---|---|
| `--app` | SWF to patch. |
| `--main` | Name of the `DoABC2` tag that holds the main ABC (for example `frame2`). New classes land here. |
| `--replace SWF[:CLASS]` | A recompiled SWF and the class it defines. Repeatable. Without `:CLASS`, the last ABC in the file is used (mxmlc emits dependencies first, the main class last). |
| `-o` | Output SWF. |

A replacement is routed to whichever `DoABC2` tag already defines its
class, so a class in `frame1` goes there and the rest to `--main`.
A class that exists nowhere is added to `--main`.

Exit codes: `0` output written; `2` usage, I/O, parse or structural
error; `3` valve (fall back to FFDec). On a valve nothing is written.

## What it does

For each `DoABC2` tag that receives replacements, in one pass:

1. Find the app scripts that define any class the fresh ABCs define.
2. Delete them, compacting the method and class index axes (every code
   operand, trait reference and init reference is remapped, branch
   offsets are fixed up when an operand changes width).
3. Merge each fresh ABC in command-line order: constant pools are merged
   with dedup, methods, classes, scripts and bodies are appended with
   full index remapping.
4. Move added scripts and classes back to the position of the ones they
   replaced (parents must be defined before children).
5. Run the verifier-lite over every method body, then re-parse the
   output in memory before anything is written.

All other tags are copied through as raw bytes, including the original
long/short tag-header form. Only modified `DoABC2` payloads are
re-encoded, using the `swf` crate's ABC writer.

## Valves

A valve means "refuse rather than guess": a surviving class or method
reference would dangle after deletion, a class defined under a
non-QName multiname, an out-of-table index, app/fresh ABC version
mismatch, a version-gated numeric operand (decimal/float) that 46.16
cannot represent, or the verifier-lite finding a newly broken body.
Garbage already present in the input is tolerated.

## Layout

| Path | Role |
|---|---|
| `bin/transplant/src/main.rs` (`ash-transplant` package) | CLI arguments and exit-code mapping only |
| `src/plan.rs`, `src/spec.rs` | `--replace` parsing, routing to tags, lazy ABC parsing, output validation |
| `src/doabc.rs` | DoABC2 payload split/join + lazy fresh-ABC entries (container framing is `ash_swf::raw`) |
| `src/codec.rs`, `src/opcodes.rs` | bytecode decode, branch fixups, encode; thin wrapper over Apache `ash_abc_core::operands` layout table |
| `src/axis.rs` | typed indices and the `Remap` type used by delete and merge |
| `src/delete/` | doomed-set computation and index compaction |
| `src/merge/` | pool merge, table merge, class reorder, batch entry point |
| `src/verify.rs` | verifier-lite (deliberately local, see note) |
| `src/dump.rs` | thin adapter over Apache `ash_inspect::abc_symbolic` (symbolic ABC dump, order-independent) |
| `src/walk.rs` | operand scanner built on `decode` |
| `src/bits.rs`, `src/cast.rs` | byte writer and checked narrowing conversions |

## Reuse vs. duplication (licence boundary)

Opcode numbers, pool-kind tags, and the 256-entry operand-layout
table are taken from the Apache `abc` crate (`ash_abc_core::op`,
`ash_abc_core::operands`, `ash_abc_core::constant_pool`); `src/opcodes.rs` is only a
thin re-export wrapper (the FFDec bare-unknown-opcode tolerance
lives in `codec::decode` on top of the empty layout for
unregistered opcodes). The structured transplant merge
(`src/merge/`, operating on the `swf` crate's structured `AbcFile`)
is retained because the Apache crates do not yet expose an
equivalent:

- Structured decode/encode and conversion to the `swf` working
  model are Apache (`ash_abc_core::structured`: `decode_abc`/`encode_abc`,
  `to_swf_abc`/`from_swf_abc`); `src/doabc.rs` only adapts them.
  What remains local is the FFDec transplant merge itself:
  `ash_abc_core::merge_abcs` concatenates with lazy first-reference pool
  interning, debug/metadata stripping and peephole rewrites, and the
  last file's version wins — semantics that cannot substitute for
  delete-then-merge-in-place with repositioning and a version-mismatch
  valve.
- The symbolic ABC dump lives in the Apache `swf-inspect` crate
  (`ash_inspect::abc_symbolic`, CLI: `dump --abc-symbolic`): every
  pool index resolved to text, methods keyed by owner/content,
  branches as instruction labels, independent of pool/method order.
  This crate's `src/dump.rs` is only a thin adapter forwarding the
  structured `AbcFile`. Tests cross-check against
  `ash_inspect::parse_bytes` summaries on a blessed SWF.
- Borrowed raw-tag container passthrough lives in the Apache
  `flex-swf` crate (`ash_swf::raw`: checked decompress, borrowed
  tag reader/index with header forms and offsets, header-preserving
  assembly). This crate keeps only the DoABC2 payload rebuild
  (`src/doabc.rs`) on top of it; untouched tags are never re-emitted
  through the `swf` crate's canonicalizing `Tag` writers.

## Build and test

```sh
cargo nextest run -p ash-transplant-lib -p ash-transplant
cargo clippy -p ash-transplant-lib -p ash-transplant --all-targets -- -D warnings
cargo run -p ashworks -- inspect dump APP.SWF --abc-symbolic > APP.symbolic.txt
```

Unit tests live in `tests/unit/` (entry `tests/unit/main.rs`). The
codec round-trip runs over every method body of the blessed
`spark-hello-world` SWF (`tests/blessed/cases/spark-hello-world/output.swf`,
its `frame2` tag).

## Comparing outputs

Byte identity against a previous binary is the strongest regression
check. When a change may legitimately reorder pools or methods,
compare `swf-inspect dump --abc-symbolic` output instead: it
resolves every index to text and lists methods in a canonical
owner/content order.

## Dependencies

- `swf` 0.5.0: ABC reading and writing, SWF header and decompression,
  final assembly of the tag stream
- `abc` (workspace, Apache-2.0): opcode and pool-kind constants
- `bitter`: byte-level reader used by the codec
- `rayon`: per-body and per-tag parallelism
- `clap`: CLI
- `proptest` (dev): codec property tests
- `swf-inspect` (workspace, Apache-2.0): symbolic ABC dump
  (`src/dump.rs` adapter) and blessed-SWF summary cross-checks
- `flex-swf` (workspace, Apache-2.0): borrowed raw-tag
  container passthrough (`src/doabc.rs`, `src/plan.rs`)

## Verifier note

`src/verify.rs` stays separate from the Apache `ash_abc_core::verify` on purpose.
The transplant needs a *tolerant* verifier: it walks unknown opcodes as
bare bytes and compares failures against the input ABC, so damage that
already existed is tolerated and only newly created damage fails. `ash_abc_core::verify`
is strict by design (AVM2 structural and stack checks, no input delta).
Folding them would mean adding a delta mode to the Apache verifier for one
LGPL caller; the split is intentional, not missing integration.
