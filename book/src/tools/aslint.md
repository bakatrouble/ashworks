# ashworks lint — ActionScript/MXML linter (formerly aslint)

Cargo binary: `ashworks` (subcommand `lint`; formerly the standalone
`aslint` binary). Lints AS3/MXML sources with the Royale
default-enabled ruleset. `ashworks lint --help` prints:

```text
Usage: ashworks lint [OPTIONS] [PATH]...
  [PATH]...   .as/.mxml files or directories (recursive), or - (stdin, AS)
      --enable <RULE>    enable a rule (comma-separated, repeatable)
      --disable <RULE>   disable a rule (disables win over enables)
      --list-rules       list rules with effective state, then exit
      --load-config <PATH>  (repeatable; later files win)
      --skip-local-config-file  skip local aslint-config.xml
      --ignore-parsing-problems[=<true|false>]
      --threads <N>      0/omitted: available parallelism capped at 16; 1: sequential
```

## Verified examples

On the `Fmt.as` from the [ashworks fmt](asformat.md) page:

```console
$ ashworks lint Fmt.as
Fmt.as:4:5: no-if-boolean: Condition is always 'true'
Fmt.as:5:1: empty-statement: Statement must not be empty
```

Exit code 1 (findings). On a clean file (`Hello.as` from the
Quickstart) it prints nothing and exits 0. Stdin works too:
`ashworks lint -` lints standard input as AS3 and reports findings as
`<stdin>:<line>:<col>: <rule>: <message>` (verified, exit 1).

`ashworks lint --list-rules` (verified) prints one `name: enabled|disabled`
line per rule. The eight default-enabled rules are:
`empty-statement`, `no-duplicate-keys`, `no-if-boolean`,
`no-leading-zero`, `no-sparse-array`, `no-with`, `unsafe-negation`,
and `valid-typeof`. Everything else is opt-in via `--enable` or an
`aslint-config.xml` config file.

## Notes

- Diagnostics are replayed in argument order for every `--threads`
  value, so results do not depend on parallelism.
