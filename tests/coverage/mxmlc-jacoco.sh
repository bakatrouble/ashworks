#!/usr/bin/env bash
# Run the reference mxmlc under the JaCoCo agent without touching the SDK.
#
# Usage: mxmlc-jacoco.sh <exec-destfile> [mxmlc args...]
#
# The caller prepares a workdir and cds into it (mirroring
# tests/collect_blessed.sh), then invokes this wrapper. It replays the stock
# SDK launch (same VMARGS the bin/mxmlc script uses on Linux) but calls the
# pinned JVM directly so the -javaagent flag can be attached inline. No
# JAVA_TOOL_OPTIONS is used, so the compiler's stdout/stderr stay clean
# (no "Picked up ..." notice).
#
# Env (all optional except JACOCO_AGENT when coverage is wanted):
#   FLEX_HOME            default /home/user/Applications/apache-flex-sdk-4.16.1-bin
#   PLAYERGLOBAL_HOME    default $FLEX_HOME/frameworks/libs/player
#   JAVA_COV             JVM binary (must run this SDK; verified with -version)
#                        default /usr/lib/jvm/java-8-openjdk/jre/bin/java
#   JACOCO_AGENT         path to jacocoagent.jar; when unset, runs without coverage
set -u
DEST="${1:?usage: mxmlc-jacoco.sh <exec-destfile> [mxmlc args...]}"
shift

FLEX_HOME="${FLEX_HOME:-/home/user/Applications/apache-flex-sdk-4.16.1-bin}"
export FLEX_HOME
PLAYERGLOBAL_HOME="${PLAYERGLOBAL_HOME:-$FLEX_HOME/frameworks/libs/player}"
export PLAYERGLOBAL_HOME
JAVA_COV="${JAVA_COV:-/usr/lib/jvm/java-8-openjdk/jre/bin/java}"

AGENT_ARGS=()
if [ -n "${JACOCO_AGENT:-}" ]; then
  mkdir -p "$(dirname "$DEST")"
  AGENT_ARGS=("-javaagent:$JACOCO_AGENT=destfile=$DEST,append=false")
fi

# Same VMARGS as $FLEX_HOME/bin/mxmlc on Linux.
exec "$JAVA_COV" "${AGENT_ARGS[@]}" \
  -Xmx384m -Dsun.io.useCanonCaches=false -Djava.util.Arrays.useLegacyMergeSort=true \
  -jar "$FLEX_HOME/lib/mxmlc.jar" "+flexlib=$FLEX_HOME/frameworks" "$@"
