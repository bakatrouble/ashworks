# flex-sdk-rs

A Rust port of the Apache Flex SDK 4.16.1 compiler and tools:
`mxmlc`, `compc`, `asc`, `asdoc`, the modern `flex` CLI, the `ffdec`
SWF decompiler, SWF/SWC inspection utilities, and more.

## Documentation

User documentation is an mdBook in [`book/`](book/) — start with
[`book/src/introduction.md`](book/src/introduction.md), or build it:

```sh
scripts/book.sh          # builds to book/book/ (git-ignored)
scripts/book.sh serve    # local mdBook dev server
```

Internal contributor notes live under `docs/workflow/`; start with
`AGENTS.md` and `docs/workflow/current-state.md`.
