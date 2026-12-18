#!/usr/bin/env python3
"""Portable `/usr/bin/time -v` stand-in (cprof.sh fallback hosts).

Usage: timewrap.py TIMEFILE -- CMD...
Runs CMD (stdout/stderr inherited), then writes GNU-time-shaped
lines (Elapsed/User/System/Maximum resident) to TIMEFILE.
Exit code is CMD's.
"""
import resource
import subprocess
import sys
import time


def fmt_elapsed(sec):
    m, s = divmod(sec, 60)
    return "%d:%06.3f" % (m, s)


def main():
    if len(sys.argv) < 4 or sys.argv[2] != "--":
        print("usage: timewrap.py TIMEFILE -- CMD...", file=sys.stderr)
        return 2
    timefile, cmd = sys.argv[1], sys.argv[3:]
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    proc = subprocess.run(cmd)
    wall = time.monotonic() - start
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    user = after.ru_utime - before.ru_utime
    sys_t = after.ru_stime - before.ru_stime
    rss_kb = after.ru_maxrss
    with open(timefile, "w") as fh:
        fh.write("\tElapsed (wall clock) time (h:mm:ss or m:ss): %s\n" % fmt_elapsed(wall))
        fh.write("\tUser time (seconds): %.3f\n" % user)
        fh.write("\tSystem time (seconds): %.3f\n" % sys_t)
        fh.write("\tMaximum resident set size (kbytes): %d\n" % rss_kb)
    return proc.returncode


if __name__ == "__main__":
    sys.exit(main())
