# swcdepends — SWC dependency dump

Cargo binary: `ashworks` (subcommand `deps`, alias `swcdepends`;
formerly the standalone `swcdepends` binary). Prints the
dependency graph of SWC libraries (which SWCs depend on which)
without modifying inputs. It accepts the full `mxmlc`
configuration surface, using it only to locate SWCs: legacy
argv forwards verbatim under the subcommand, and
`ashworks deps --help` prints the clap help for the modern
spelling subset.

## Help

Java-style interface (verified):

```sh
ashworks deps -help syntax   # usage; no default variable
ashworks deps -help list     # includes -dependency.* variables (below)
ashworks deps -version       # Version 4.16.1 build 20171115
```

Dependency-specific variables (from the verified `-help list`):

- `-dependency.minimize-dependency-set`
- `-dependency.show-external-classes`
- `-dependency.show-swcs [swc-name] [...]`
- `-dependency.show-types`
- `-dependency.types [type] [...]`

## Verified example

Point it at a flexlib:

```sh
ashworks deps +flexlib="$FLEX_HOME/frameworks"
```

Executed against the built binary: exit 0, stdout begins with
`Loading configuration file …/frameworks/flex-config.xml`, followed
by one block per SWC — the SWC path, then its dependencies indented
under it, for example:

```text
…/frameworks/libs/textLayout.swc:
	…/frameworks/libs/player/27.0/playerglobal.swc
…/frameworks/libs/core.swc:
	…/frameworks/libs/player/27.0/playerglobal.swc
```

Add `-compiler.library-path` to scan additional directories, and
`-dependency.show-swcs <name>` to restrict the dump to matching
SWCs (exact or suffix name match). Verified: with
`-compiler.library-path . -dependency.show-swcs lib` in a directory
whose SWC did not match the filter, only the `Loading …` line was
printed (exit 0).

Use [`ashworks inspect linked`](ashworks.md) instead when you need
per-script "why was this included" analysis of a link report.
