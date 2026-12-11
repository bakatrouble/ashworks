#!/usr/bin/env bash
# Run the reference compc under the JaCoCo agent without touching the SDK.
# Usage: compc-jacoco.sh <exec-destfile> [compc args...]
# Mirrors tests/coverage/mxmlc-jacoco.sh but launches compc.jar.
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
