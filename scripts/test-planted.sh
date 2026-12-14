#!/usr/bin/env bash
#
# Plants wrong answers in a copy of the hub's suite and runs the suite's reader on it. The reader
# has to fail, and to name every case planted. A reader that passes, or that misses one, is the
# fault. Needs python3 and the suite that scripts/fetch-references.sh fetches.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

HUB=".references/hubs/ltr8-http"
COPY="$(mktemp -d)"
trap 'rm -rf "$COPY"' EXIT

mkdir -p "$COPY/conformance/cases"
python3 -I "$HUB/conformance/tools/ltr8cases.py" plant --kind answer \
  --cases "$HUB/conformance/cases" --out "$COPY/conformance/cases" | tee "$COPY/planted"
cp "$HUB/conformance/cases/README.md" "$COPY/conformance/cases/"

if LTR8_HUB_HTTP="$COPY" cargo test --locked --test hub the_port_answers_every_case \
  >"$COPY/output" 2>&1; then
  echo "the reader passed a suite with wrong answers in it" >&2
  exit 1
fi

missed=0
while read -r id; do
  if ! grep -q "\"$id: " "$COPY/output"; then
    echo "the reader did not name $id" >&2
    missed=1
  fi
done <"$COPY/planted"
[ "$missed" = 0 ] && echo "the reader failed, and named each planted case"
exit "$missed"
