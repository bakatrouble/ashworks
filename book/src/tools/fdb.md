# fdb — Flash Player debugger command line

Cargo binary: `ashworks-compat` (multicall; invoked as `fdb` via its link or the explicit `ashworks-compat fdb` form). An interactive command-line debugger front-end
for a debug Flash Player. It is **not** a clap tool: there is no
`--help` flag.

## Verified startup behaviour

Running `fdb` with no arguments (stdin at EOF) prints the banner
and prompt, then exits 0:

```text
Apache fdb (Flash Player Debugger) [build development]
Copyright 2017 The Apache Software Foundation. All rights reserved.
(fdb)
```

`fdb --help` prints the same banner/prompt on stdout, reports
`Unknown command-line argument: --help` on stderr, and exits 0
(verified) — the prompt loop then reads commands from stdin until
EOF or `quit`.

## Interactive help (verified)

Typing `help` at the `(fdb)` prompt lists the commands (verified
output, abridged here only in layout):

```text
bt (bt)             Print backtrace of all stack frames
break (b)           Set breakpoint at specified line or function
continue (c)        Continue execution after stopping at breakpoint
file (fil)          Specify application to be debugged
help (h)            Display help on fdb commands
info (i)            Display information about the program being debugged
kill (k)            Kill execution of program being debugged
list (l)            List specified function or line
next (n)            Step program
print (p)           Print value of variable EXP
quit (q)            Exit fdb
run (r)             Start debugged program
set (se)            Set the value of a variable
step (s)            Step program until it reaches a different source line
tutorial (t)        Display a tutorial on how to use fdb
watch (wa)          Add a watchpoint on a given variable
what (wh)           Displays the context of a variable
where (w)           Same as bt
```

`help <command>` prints full documentation for one command, and
`tutorial` prints the built-in walkthrough. Unknown commands are
reported (`Unknown command 'exit', ignoring it` — verified) and the
loop continues; use `quit` to exit.

## Debugging a session

**Planned / unverified in this book's verification pass:** attaching
to a running debug player (the player connects to fdb on TCP port
7935; `connect` dials out to a player on 7936), setting breakpoints,
and stepping were not exercised end-to-end here — that needs a debug
player oracle. The interactive banner/help/prompt behaviour above
is verified; treat live-session transcripts in other docs as
reference material, not as checked examples from this book.

Design notes for the port live in `docs/workflow/fdb.md` in the
repository.
