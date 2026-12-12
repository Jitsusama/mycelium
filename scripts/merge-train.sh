#!/usr/bin/env bash
# Mycelium's own main takes no more heads. The crate lives in core.nix
# under mycelium/ since core.nix's merge
# 60c35d9d73de8ec101e927fd7a32739918302902,
# and a head for it is cut from core.nix's main and lands as
# mycelium/AGENTS.md there says. The train that landed heads here
# ended with that merge. This file stands so that whoever still runs
# main's copy of it is told so, and ends 1.
# `stop TIP` ends 2, which is what it always said where no landing's
# word stood: whoever stops a landing reads that end and ends the
# landing's command, where an end of 1 would have it asked again.
if [[ ${1:-} == stop ]]; then
  echo "merge-train: nothing lands on this repository's main any more, so no" \
    "landing stands here to stop: end the landing's command. Mycelium lands in" \
    "core.nix now, under mycelium/, since core.nix's merge" \
    "60c35d9d73de8ec101e927fd7a32739918302902." >&2
  exit 2
fi
echo "merge-train: mycelium lands in core.nix now, under mycelium/, since" \
  "core.nix's merge 60c35d9d73de8ec101e927fd7a32739918302902," \
  "and nothing lands on this repository's main any more: cut the head from" \
  "core.nix's main and land it as mycelium/AGENTS.md there says." >&2
exit 1
