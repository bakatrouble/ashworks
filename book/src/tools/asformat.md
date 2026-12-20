# ashworks fmt — ActionScript formatter (formerly asformat)

Cargo binary: `ashworks` (subcommand `fmt`, alias `format`; formerly
the standalone `asformat` binary). Formats AS3/MXML source files.
This is a clap subcommand: `ashworks fmt --help` prints:

```text
Usage: ashworks fmt [OPTIONS] <PATH>...
  <PATH>...   .as/.mxml files or directories (recursive), or - for stdin
  -w, --write-files    write formatted output back to each file
  -l, --list-files     list files whose formatting differs
      --check          exit non-zero if any file would change
      --use-spaces     indent with spaces instead of tabs
      --tab-size <N>   spaces per indent level (with --use-spaces)
      --max-blank-lines <N>
      --no-final-newline
      --semicolons <insert|ignore|remove>
      --load-config <PATH>  (repeatable; later files win)
      --skip-local-config-file
      --threads <N>    0/omitted: available parallelism capped at 16; 1: sequential
```

A local `asformat-config.xml` in the working directory is loaded
automatically unless `--skip-local-config-file` is given.

## Verified examples

Given `Fmt.as`:

```as3
package {
public class Fmt {
public function f():void {
if (true) {
;
}
}
}
}
```

`ashworks fmt Fmt.as` prints (exit 0, file unchanged):

```as3
package {
	public class Fmt {
		public function f(): void {
			if (true) {
				;
			}
		}
	}
}
```

`ashworks fmt --check Fmt.as` exits 1 and prints nothing when the file
would change (verified on an unformatted one-line file).

## Behaviour notes (from --help and the formatter doc)

- Indentation follows brace/bracket depth; the formatter never
  joins or splits lines, so an all-on-one-line file stays on one
  line (verified: `package{public class Foo{...}}` formats to a
  single line with normalized spacing).
- One file argument prints to stdout. Multiple files require
  `--write-files` or `--check`.
- `--threads` results are identical for every value: per-file
  output is replayed in argument order.
- Exit codes: 0 ok; 1 parse/format error, or `--check` with a dirty
  file; 2 CLI misuse.

