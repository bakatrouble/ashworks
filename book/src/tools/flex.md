# flex — the modern command line

Cargo binary: `flex` (version `0.1.0`). Compilation is delegated to
the classic `mxmlc`/`compc` pipelines, so diagnostics, exit codes,
and SWF output match an equivalent classic invocation.

```text
$ flex --help
Usage: flex <COMMAND>
Commands:
  build           Compile target(s) to SWF(s) (the mxmlc compile path)
  check           Run the full diagnostic pipeline without writing outputs
  dump-config     Write the effective configuration dump for an invocation
  library         Build a library (.swc) (the compc compile path)
  convert-config  Convert layered flex-config.xml file(s) to flex.toml
  completions     Print shell completions for flex to stdout
```

## Verified examples

```sh
flex build --flexlib "$FLEX_HOME/frameworks" --output HelloFlex.swf Hello.as
flex check --flexlib "$FLEX_HOME/frameworks" Hello.as
flex library --flexlib "$FLEX_HOME/frameworks" \
             --source-path . --include-classes Greeter --output lib2.swc
```

All executed: `build`/`library` print `Loading configuration file …`
plus the output path and size (exit 0); `check` prints only the
`Loading …` line and writes nothing (exit 0).

```sh
flex dump-config --flexlib "$FLEX_HOME/frameworks" \
                 --output dump.txt Hello.as
```

Verified (exit 0): prints `Writing configuration dump to dump.txt`
and then **proceeds to compile** (`Hello.swf` is written too) — the
dump is an extra artifact, not a dry run.

```sh
flex completions bash > flex.bash   # also: elvish, fish, powershell, zsh
```

Verified: prints a `_flex()` completion function generated from the
command-line definition.

```sh
flex convert-config --convert-config "$FLEX_HOME/frameworks/flex-config.xml" \
                    --output converted.toml
```

Verified on the bin SDK `flex-config.xml` (exit 0): variables that
have no `flex.toml` representation are reported as warnings
(`… Warning: unsupported configuration variable 'compiler.as3' is not
representable in flex.toml and was omitted`) and a header comment in
the output records how many were omitted. `--convert-main` /
`--convert-kind` name the single emitted `[[target]]`.

## Shared options

`build`, `check`, `dump-config`, and `library` share the option
surface — run `flex build --help` for the generated list. Groups:

- Environment/config: `--flexlib`, `--configname`, `--load-config`
  (repeatable), `--project`, `--no-project`.
- Paths: `--source-path`, `--library-path`,
  `--external-library-path`, `--locale`, `--theme`, `--namespace`.
- Inclusion: `--externs`, `--includes`, `--include-libraries`,
  `--include-resource-bundles`, `--runtime-shared-library-path`,
  `--runtime-shared-libraries`, `-o/--output`, `--target-player`.
- Build toggles: `--debug`, `--optimize`, `--strict`, `--warnings`,
  `--jobs`/`-j` (port-only; absent = 1 worker, bare = available
  parallelism), `--link-report`, `--diagnostics-format`
  (`text|json|sarif`), `--diagnostics-output`, and `--target`
  (repeatable multi-target specs `<source>[=<output>]`).

## Projects: flex.toml

`flex build --project flex.toml` (or bare `flex build` in a
directory whose `flex.toml` is discovered by walking up from the
cwd) builds the declared targets. Precedence: explicit CLI flags
beat `flex.toml`, which beats the `flex-config.xml` layers.
`--no-project` disables auto-discovery (it is never forwarded to
the pipeline).

Schema (from `bin/flex-cli/src/flex/project/schema.rs`): top-level
tables `[project]`, `[compiler]`, and `[[target]]` entries.

- `[project]`: `name`, `flexlib`, `configname`.
- `[[target]]`: `name`, `kind` (`application` default, or
  `library`), `main` (required), `output`, `compiler` (per-target
  overrides).
- `[compiler]` / target `compiler` keys include `source-path`,
  `library-path`, `external-library-path`, `locale`, `theme`,
  `namespace`, `load-config`, `include-libraries`,
  `include-resource-bundles`, `runtime-shared-library-path`,
  `runtime-shared-libraries`, `rsl-domain`, `defines`, `externs`,
  `includes`, `keep-as3-metadata`, `frames` (`{label, classes}`),
  `target-player`, `swf-version`, `debug`, `optimize`, `strict`,
  `accessible`, `use-network`, `warnings`,
  `show-actionscript-warnings`, `show-binding-warnings`,
  `show-deprecation-warnings`, `keep-generated-actionscript`,
  `static-link-runtime-shared-libraries`,
  `include-inheritance-dependencies-only`, `benchmark`,
  `resource-bundle-list`, `default-size`,
  `default-background-color`, `default-frame-rate`,
  `default-script-limits`, `jobs`, `link-report`,
  `diagnostics-format`, `diagnostics-output`.
- Unknown keys are hard errors naming the key and its position.
  Relative path values (`main`, `output`, `flexlib`, source/library
  paths, theme, load-config) resolve against the project file's
  directory, not the cwd. Values containing `{...}` tokens
  (`{locale}`, `${flexlib}`, `{playerglobalHome}`) pass through to
  the driver's own expansion.

Verified project example:

```toml
[project]
name = "demo"
flexlib = "/path/to/apache-flex-sdk-4.16.1-bin/frameworks"

[[target]]
name = "app"
kind = "application"
main = "Hello.as"
output = "out/Hello.swf"
```

```sh
mkdir -p out
flex build --project flex.toml   # or just: flex build
```

Executed: exit 0, `Loading configuration file …` + the `out/Hello.swf`
path/size line; bare `flex build` in the same directory behaves
identically (auto-discovery). Without the `mkdir -p out`, the same
command fails with exit 2 and
`Error: cannot write '…/out/Hello.swf': No such file or directory`
(verified) — create output directories first.

Full schema rationale: `docs/workflow/toml-project.md` in the
repository.
