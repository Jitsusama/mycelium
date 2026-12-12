#!/usr/bin/env bash
# The cases of the two scripts that landed heads here and now only say
# where the crate lands: what each ends by, that it says its one
# sentence to stderr alone, and that the sentence names core.nix's
# merge by its whole sha, so neither lands with the name left blank.
#
#   lands-in-core-test.sh TRAIN GATE
set -euo pipefail

usage="lands-in-core-test.sh TRAIN GATE"
train=$(realpath "${1:?Name the train: ${usage}}")
gate=$(realpath "${2:?Name the gate: ${usage}}")
work=$(mktemp -d)
trap 'rm -rf "${work}"' EXIT
failed=0

# says WHAT END WORDS SCRIPT [ARG...]: the script, asked so, ends END,
# says WORDS and core.nix's merge by a whole sha on stderr, and
# nothing on stdout.
says() {
  local what=$1 end=$2 words=$3 code=0 lines
  shift 3
  bash "$@" > "${work}/out" 2> "${work}/err" || code=$?
  lines=$(wc -l < "${work}/err")
  if ((code != end)); then
    echo "not ok: ${what}: it ended ${code}, not ${end}"
    failed=1
  elif [[ -s ${work}/out ]]; then
    echo "not ok: ${what}: it said something on stdout"
    failed=1
  elif ! grep -qF -- "${words}" "${work}/err"; then
    echo "not ok: ${what}: it didn't say: ${words}"
    failed=1
  elif ! grep -qE "core\.nix's merge [0-9a-f]{40}[,.]" "${work}/err"; then
    echo "not ok: ${what}: it named core.nix's merge by no whole sha"
    failed=1
  elif ((lines != 1)); then
    echo "not ok: ${what}: it said more than its one line"
    failed=1
  else
    echo "ok: ${what}"
  fi
}

sent="cut the head from core.nix's main and land it as mycelium/AGENTS.md there says."
head=0123456789abcdef0123456789abcdef01234567
tip=89abcdef0123456789abcdef0123456789abcdef

says "the train asked nothing sends its caller to core.nix" \
  1 "merge-train: mycelium lands in core.nix now, under mycelium/" "${train}"
says "the train asked to make a tip makes none" 1 "${sent}" "${train}" make "${head}"
says "the train asked to land a tip lands none" 1 "${sent}" "${train}" land "${tip}"
says "the train asked to stop a landing says none stands and ends as it did where none stood" \
  2 "no landing stands here to stop: end the landing's command." "${train}" stop "${tip}"
says "the gate asked nothing sends its caller to core.nix" \
  1 "writers-gate: mycelium lands in core.nix now, under mycelium/" "${gate}"
says "the gate asked of a head runs nothing" 1 "${sent}" "${gate}" "${head}"
says "the gate asked of a head and its tip runs nothing" 1 "${sent}" "${gate}" "${head}" "${tip}"

if ((failed)); then
  echo "lands-in-core-test: FAILED"
  exit 1
fi
echo "lands-in-core-test: all passed"
