#!/usr/bin/env bash
# Run the reference compc (SWC library compiler) under the JaCoCo agent without
# touching the SDK.  Mirrors tests/coverage/mxmlc-jacoco.sh; the only difference
# is the jar launched (compc.jar / flex2.tools.Compc).
#
# Usage: compc-jacoco.sh <exec-destfile> [compc args...]
#
# The caller prepares a workdir and cds into it.  Same VMARGS as $FLEX_HOME/bin/compc.
# No JAVA_TOOL_OPTIONS is used, so stdout/stderr stay clean.
#
# Env (all optional except JACOCO_AGENT when coverage is wanted):
#   FLEX_HOME            default /home/user/Applications/apache-flex-sdk-4.16.1-bin
#   PLAYERGLOBAL_HOME    default $FLEX_HOME/frameworks/libs/player
#   JAVA_COV             JVM binary (must run this SDK)
#   JACOCO_AGENT         path to jacocoagent.jar; when unset, runs without coverage
set -u
DEST="${1:?usage: compc-jacoco.sh <exec-destfile> [compc args...]}"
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

exec "$JAVA_COV" "${AGENT_ARGS[@]}" \
  -Xmx384m -Dsun.io.useCanonCaches=false -Djava.util.Arrays.useLegacyMergeSort=true \
  -jar "$FLEX_HOME/lib/compc.jar" "+flexlib=$FLEX_HOME/frameworks" "$@"
